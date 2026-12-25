---
contract: adr/v1
kind: decision
verb: add
capability: glyphs
basis:
  - operator: aaronsb
    level: directed
    said: "I'd like you to take on the work mostly autonomously"
    via: "in conversation with the drafting session, 2026-12-24, on the plan that moves vtium-config to a repository and packages of its own"
  - evidence: "Read 2026-12-24 at 65f2e0522: vtium-font-helper's serve/wire.rs opens each request with VTVSREQA and refuses another layout. A reply starts with a kind and a length, and nothing in it names a version."
  - evidence: "Read 2026-12-24 at 65f2e0522: vtium-config-core's found/cache.rs keeps the helper's font descriptions, and accepts the file when its layout and vtium-config's own version match. The helper's version is no part of it."
  - evidence: "Read 2026-12-24 at 65f2e0522: vtium-font-helper's serve/args.rs refuses an option it does not know, says why in a failed frame on standard output, and exits with status 2 before it reads a request."
  - evidence: "Read 2026-12-24 at d14978adf: vtium-config-core's discover.rs starts another helper after every 256 font files, and vtium-config's helper/steps.rs shows and saves answers while a scan still runs."
  - evidence: "Read 2026-12-24 at d14978adf: batch/needed.rs and flowcli/mod.rs in vtium-config-core drop the fonts whose answer is unknown, and commands/mod.rs gives no warnings where the helper fails."
agent:
  name: Claude
  model: claude-opus-5-6
considered:
  - operator: advisor
    said: "I'd keep one protocol until beta, with these changes. D5 is the largest gap. One scan can run many helpers. … Observable 19 promises a rescan on every upgrade. I'd narrow it to every change of description revision. … D2 needs a permanently stable, small, bounded hello format independent of N. … D4 also needs a caller audit."
    via: Leander, a Codex session, over attend, 2026-12-24, after reading this record at c255dea9b against the code; D2, D4 and D5 were changed to match
  - operator: aaronsb
    said: "3 yes 4 yes"
    via: "session chat, 2026-12-25, answering the steering session's questions on the record's two probes: go on without previews and name the package to upgrade, and one protocol at a time until the first beta"
    covers: [when they differ, one number at a time]
observable:
  - "With a font helper of another protocol installed, vtium-config opens, edits and saves settings, and says once which package to upgrade."
  - "After an upgrade of the font helper that changes its descriptions, vtium-config asks it about each font again and shows no description from before."
  - "When the helper is replaced in the middle of a scan, no list and no cache holds answers of both."
  - "The console starts the font helper with the same words as before."
status: accepted
date: 2026-12-24
deciders:
  - aaronsb
related:
  - ADR-1200
  - ADR-1531
---

# ADR-1210: vtium-config and the font helper agree on a protocol before either trusts the other's bytes

## Summary

- **Decided:** the protocol between a program and the font helper has a number. `vtium-config` names the number it speaks when it starts the helper, and the helper answers with its own before anything else. Where the two differ, `vtium-config` goes on without previews and font lists, and says which package to upgrade. vtium owns both ends: the helper, and a small client library that `vtium-config` uses.
- **Trades away:** the two packages cannot be mixed freely. A change to the protocol means that both are upgraded before previews work again.
- **One-way?** No. The number and the option can be dropped again while nobody outside vtium's repositories uses the client.
- **Probes:**
  - *Confident (when they differ):* `vtium-config` still opens and saves settings when the helper does not match, with the previews off and one message. Is that better than refusing to start?
  - *Not confident (one number at a time):* the helper speaks only its newest protocol, so the packages have to match each time it changes. Is that fine until the first beta, or should a helper also speak the one before it?
- **Inversion:** Between requiring the exact same version of both packages, which is simple and forces an upgrade of both for every release, and never changing the protocol, which would freeze work on fonts.

## Context

`vtium-config` starts the same font helper as the console, for its previews, its font lists and its checks. Both have always come from one build in one package, so nothing had to check that they fit. The move of `vtium-config` to a package of its own ends that.

Two things then go wrong without a word. The helper refuses a request it does not understand, but nothing protects the reply: a frame whose meaning changed is read as if it had not. And `vtium-config` keeps what the helper said of each font in a cache that names only `vtium-config`'s version, so after an upgrade of the helper alone it goes on showing the old answers.

The console is not affected. Its package holds the helper, and the two are always one build.

## Decision

### D1: the protocol has a number

The number covers the requests, the replies, the glyph sets and font descriptions inside them, and what each failure means. Any change to those raises it by one, whether or not old bytes would still parse. A release's own version is no substitute, because most releases change nothing here.

A test keeps the encoded bytes of each request and reply beside the number, and fails when the bytes change and the number does not.

### D2: the program names its number, and the helper answers first

A client starts the helper with `--protocol N` as its first option. The helper's first frame is then a greeting: its own number, the revision of its font descriptions, and its release version for messages.

- **The greeting's form never changes,** whatever the number is, and it has a small fixed bound. It is the one thing that two versions can always read of each other.
- **The helper sends it once, before it waits for a request.** It sends it after its own setup, because it may start itself again on the way there. Today's report on the sandbox waits for the first request, so the greeting cannot travel with that.
- **The client sends nothing until it has read the greeting.** The wait counts against the deadline for the start.

A client tells four outcomes apart, and never by reading the words of a message:

| What comes | What it means |
|---|---|
| A greeting with the client's number | They fit |
| A greeting with another number | They do not fit. The helper then ends |
| A failure frame before any greeting | The helper is older than this decision, or could not start. The client says both, with the helper's reason, cut short and without control characters |
| Nothing in time, or any other bytes | No helper. The client reads nothing after them |

In each case but the first, the client ends the process and waits for it, and the failure ends the whole piece of work. It does not try again for each font.

The check happens on the process that the client goes on to use. Without the option the helper behaves as before, so the console's start does not change. A `vtium-config` from before this decision sends no number, so a change that raises the number also changes the marker that opens a request. The helper then refuses the old client, as it refuses another layout today.

### D3: vtium owns the client

A library in vtium offers what a program needs of the helper: a cell's size, a set of glyphs, a pointer picture, the sources of a font set, and the description of a font file. It holds the encoding, the bounds, the deadlines, the account it runs the helper as, and the end of the process. `vtium-config` chooses the files, the words on screen and what to keep, and no longer builds or reads a frame itself.

### D4: when they do not match

- `vtium-config` opens, edits, checks and saves as usual. Where a preview or a font list would stand, it says that the font helper speaks another protocol and names the package to upgrade. It says so once in a session.
- An answer that did not come is unknown. It is never shown as a missing font, an empty list or a passed check. Some callers drop such answers today, so the work goes through each of them.
- A step that needs a certain answer, such as the check that an install draws its text, stops and says why, as it does today when the helper fails.
- The packages state the number too. The console's package provides it and `vtium-config`'s package requires it, so a package manager upgrades both or neither. The check at the start is for everything a package manager does not see, such as a build of one's own.

### D5: a scan and its cache belong to one revision

The revision of the font descriptions goes up when a description's bytes change, and also when the helper recognizes other files as fonts or gives other reasons for refusing one. The cache keeps both kinds of answer.

- **The cache holds the number and the revision** that its answers came from. Another pair makes it unused.
- **A scan asks for the pair before it uses the cache,** also when the cache answers for every font. It asks once, and does not start a process for each font.
- **Each helper the scan starts later must give the same pair,** before the client sends it a path. A long scan starts several, and an upgrade can fall between two of them.
- **Where the pair changes, the scan's answers are thrown away,** those already on screen included, and the scan starts again once. If it changes again, the rest is unknown. No list and no cache ever holds answers of two revisions.
- **Without a valid greeting,** the cache is neither used nor rewritten.

### D6: the order

The helper learns the option first. Then the client arrives with its tests, and `vtium-config`'s callers move to it in groups: glyphs, pointers, sources, descriptions. The cache follows the descriptions. The tests replace the helper alone at each of these points: before a scan whose fonts are all in the cache, after the first 256 of 257 new fonts, and in the command line's scan as well as the screen's. All of it is in place before `vtium-config` has a package of its own.

## Consequences

### Positive

- An upgrade of one package can no longer show wrong glyphs or old descriptions.
- `vtium-config` loses its largest tie to the inside of a vtium crate.

### Negative

- Every change to the protocol now costs a number, a look at the saved bytes, and a release of both packages.
- Each start of the helper from `vtium-config` waits for one more frame.

## Alternatives considered

- **Compare the release versions.** Rejected: it would ask for an upgrade of both packages at every release, though most change nothing between them.
- **Put a version in every reply.** Rejected: the console reads thousands of frames, and one check at the start says as much.
- **Ship a second helper with `vtium-config`.** Rejected: a person would then see a preview from one build and a console drawn by another, which is what the preview exists to prevent.
- **Read the fonts inside `vtium-config` when the helper does not match.** Rejected: the helper is a separate program so that a hostile font file meets a sandbox.
