---
contract: adr/v1
kind: decision
verb: constrain
capability: process
basis:
  - operator: aaronsb
    level: guided
    said: "are we linting for dead code that has no paths?"
    via: "the maintainer in conversation with the steering session, 2026-11-29, in the morning, as the steering session's decisions record it"
  - operator: aaronsb
    level: directed
    said: "yes. I suspect we might have some because of the way we've iterated on vtium-config, which has more LOC than vtium itself"
    via: "the same conversation, 2026-11-29, on building a check for public items that nothing uses"
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "Yes, it's unused [code that only tests call counts as unused]"
    via: the maintainer in conversation with the steering session, 2026-11-29, through the question tool, after the first count of make unused (174 findings)
    covers: [what counts]
  - operator: aaronsb
    said: "Move them behind cfg(test) [test hooks other crates' tests use]"
    via: the maintainer in conversation with the steering session, 2026-11-29, through the question tool, after the first count of make unused (174 findings)
    covers: [test hooks]
  - operator: aaronsb
    said: "Table text under cfg(test) [the bounds tables]"
    via: the maintainer in conversation with the steering session, 2026-11-29, through the question tool, after the first count of make unused (174 findings)
    covers: [the bounds tables]
  - operator: aaronsb
    said: "Cover tools too"
    via: the maintainer in conversation with the steering session, 2026-11-29, through the question tool, after the first count of make unused (174 findings)
    covers: [the tools]
status: accepted
date: 2026-11-29
deciders:
  - aaronsb
related:
  - ADR-1514
  - ADR-1505
---

# ADR-1515: vtium fails on a public item that no code outside tests uses, and on each opt-out of rustc's dead-code lint

## Summary

- **Decided:** A check of vtium's own, `make unused`, lists every bare `pub` item of a workspace library crate that no code outside tests names, and every `allow(dead_code)` and `expect(dead_code)` outside tests, with the item each covers (D1). A use is a mention of the item's name in code outside tests, in the item's own crate or a crate that depends on it, through `use` lines, re-exports, aliases and paths. A use from any crate's tests does not count, except for a crate that only tests use (D2). A trait impl's methods, an item that code outside Rust calls, a binary's `main`, an item that exists only for rustdoc, and a generated file's items are never findings (D3). An item that stays though nothing uses it is listed in `tools/unused/exempt.tsv` with its reason, and a row that matches nothing is a finding of its own (D4). The check runs once as a count, the code it finds is deleted in a card of its own, and only then does `make unused` join the gate line (D5). The tool is a package of its own, `tools/unused`, that reads the source with the lexer and the source tree of the words check, `tools/strings`, and builds no crate (D6).
- **Trades away:** The check matches names, not resolved paths, so an unused item that shares its name with a used one passes, and the check misses it. Code that a crate keeps only for other crates' tests, such as a setter that a test calls to put in a stand-in, counts as unused, so each such item moves under `#[cfg(test)]` or a feature that only tests turn on, or goes in the exemption table. The tool is code vtium keeps itself, about 1,650 lines with its tests.
- **One-way?** No. The check adds a tool and a Makefile target, and removing them changes nothing else. The deletion it leads to is ordinary code removal, which the history keeps.
- **Probes:**
  - *Confident (what counts):* a use from a test does not count, so an item that only tests name is a finding (D2). Lean: this, because a test that exercises code nobody else calls keeps that code alive without a purpose, which is the dead code the maintainer asked about. Is that the rule you want?
  - *Not confident (test hooks):* 121 of the 136 unused items are named by tests and by nothing else. Some are hooks that a crate keeps for other crates' tests, such as `App::set_power`, which vtium's tests call to put in a stand-in for the power keys, and the GPU stand-in's counters in vtium-render. Others are helpers that only the crate's own tests call. Lean: the deletion card moves each hook under `#[cfg(test)]` or a `test-hooks` feature that only `[dev-dependencies]` turn on, so the shipped binary leaves them out, and lists in the exemption table only what cannot move. Do you want the hooks moved, or exempted as they are?
  - *Not confident (the bounds tables):* each crate's bounds.rs marks its table of bounds `#[cfg_attr(not(test), allow(dead_code))]`, because only the test that checks the README reads the table's text. That makes 14 of the 38 opt-outs. Lean: the deletion card puts the table's text under `#[cfg(test)]`, which needs no opt-out, rather than exempting the 14. Is that the change you want there?
  - *Not confident (the tools):* the check covers the libraries under `tools/` as well as `crates/`. vtium-testfont, which writes the test fonts, has 7 findings, because the harnesses that depend on it use only part of it in their code. Lean: cover the tools, because a harness's dead code costs as much to read as a crate's. Should the check cover only `crates/`?
- **Inversion:** Between rustc's lint alone, which sees one crate at a time, and an analysis of the whole program by the compiler, such as an index from rust-analyzer. vtium reads every crate's source by name, as the words check does, and errs toward calling an item used.

## Context

rustc's `dead_code` lint, which the gate line's `-D warnings` makes an error, covers only the items a crate does not export. A bare `pub` item of a library crate can be used by another crate, so rustc never flags it, even when no crate in the workspace names it (`basis`). vtium-config is ten library crates and a binary, built across many waves, and holds more lines than the console itself. The maintainer suspects that the waves left code behind (`basis`).

A first count on this record's tree, at the integration branch of 2026-11-29, found 136 `pub` items that no code outside tests names, among 8,715 that it held to the rule in 37 library crates: 82 methods, 32 functions and 22 constants. It also found 38 opt-outs of the lint: 32 `allow(dead_code)` and 6 `expect(dead_code)`. The counts by crate are in the card's report. Of the 136 items, 15 are named nowhere, not even by a test, such as vtium-font's `UNICODE_VERSION`, which repeats vtium-term's. The other 121 are named only by tests: hooks that a crate keeps for other crates' tests, and helpers that only its own tests call. Some are plain leftovers: vtium-config's `kitty` module keeps a `show` and a `delete` that its later copy in vtium-config-core replaced.

The words check of ADR-1514 already lexes every `.rs` file under `crates/` and `tools/`, works out the module each file is and which package it belongs to, reads each manifest's dependencies, and marks the code that `#[cfg(test)]` and `#[test]` cover. A check of unused items needs the same reading.

## Decision

### D1: the check and its findings

`make unused` runs the tool of D6 on the whole tree and prints one line for each finding, as `path:line: kind: name`, and then a table of the findings by crate and kind. It exits 1 when it finds anything. There are three kinds of finding:

1. **An unused item.** A bare `pub` fn, const, static, struct, enum, union, trait or type alias of a library crate, or a `pub` method or constant of an inherent impl block, `impl Type { … }`, that no code outside tests names, by the rules of D2. The kind is the item's kind, and the name is its name, or `Type::name` for an item of an impl block. `pub(crate)` and the other restricted forms are left to rustc's lint, which covers them.
2. **An opt-out of the dead-code lint.** Each `allow(dead_code)` and `expect(dead_code)` outside tests, plain or inside `cfg_attr`, on an item, a field, a variant or a whole module. The kind is `allow(dead_code)` or `expect(dead_code)`, and the name says what it covers, such as `struct Bound` or `the module`.
3. **A stale exemption.** A row of the exemption table of D4 that no finding matches.

A library crate is a package of the workspace with a `src/lib.rs`. Its items are those of every file under its `src/` folder, except the files of its binaries: `main.rs`, the files under `src/bin/`, and the files that only a `main.rs` declares. rustc's lint already covers a binary's items. A fuzz package and a package with a `[workspace]` of its own are not library crates of the workspace.

### D2: what counts as a use

- **A mention by name.** The tool finds each identifier in the code, outside comments and outside `use` declarations. An item counts as used when its name is mentioned anywhere it could mean that item. A function's mention inside the function itself, as a call to itself, does not count.
- **How the name is written.** A free item is used through a bare mention, `name`, or after a path, `module::name`. A method or an impl block's constant is used after a `.`, as in `x.name()`, or after a path that starts with its type, with `Self`, with a type alias, or with a name that is no struct, enum, union or trait of the tree, such as a generic parameter. A field access and a method call look the same, so a field named like a method counts as a use of the method.
- **From where.** A mention counts when it is in code outside tests, in the item's own crate or in a crate that can name it. A crate can name the items of each crate its `[dependencies]` reach, directly or through other crates of the tree. A mention in a crate that cannot name the item does not count. A test is what ADR-1514 D5's "Where a test is" counts as one. That is a file under `tests/`, `benches/`, `examples/` or `fuzz/`, a file named `tests.rs` or ending in `_tests.rs`, and any code under `#[cfg(test)]` or `#[test]`. A doc test lives in a comment, so it is a test too.
- **A crate that only tests use.** A crate that some manifest names under `[dev-dependencies]` and none names under `[dependencies]`, such as vtium-parse-recorder, which records the parser's actions for its tests, exists for tests. A mention in a test counts for its items, through the `[dev-dependencies]` of the test's crate.
- **`use` lines, re-exports and aliases.** A `use` line is not a use, so a `pub use` that re-exports an item keeps it only if some code names it. Code that names the item through the re-export mentions its name, so that use counts. An alias, `use path::name as other`, makes each mention of `other` a mention of `name`.
- **Attributes and build scripts.** A name inside a string literal of an attribute counts as a mention, as `#[serde(default = "path::fill")]` names a function. Each name inside a string literal of a `build.rs` counts too, because a build script writes code that the crate includes from its build folder, which the tool does not read.
- **Erring toward used.** Where the tool cannot tell which item a mention means, it counts the mention for each item it could mean. Two methods named `len` are both used when code calls `.len()` on anything. So the check misses an unused item whose name another item shares, and it never reports an item that some code names.

### D3: what is never a finding

- A method of a trait impl, `impl Trait for Type`, and an item of a trait's own body, because the trait decides that they exist.
- An item of an `extern` block, an `extern "C" fn`, and an item under `#[no_mangle]` or `#[export_name]`, which code outside Rust calls.
- A binary's `main`, and every item of a binary, which rustc's lint covers.
- An item under `#[cfg(doc)]` or `#[cfg(doctest)]`, which exists only for rustdoc, such as vtium-term's page of doc tests.
- An item of a generated file, one that says so in its first lines, because the change that removes it belongs in its generator.
- An item that a derive or a macro needs is named in the code that uses the derive or the macro, through its attribute's strings or the macro's tokens, so it counts as used by D2.

### D4: the exemption table

`tools/unused/exempt.tsv` lists each item that stays although nothing uses it. Each row holds the file's path from the tree's root, the item's name as its finding gives it, and the reason it stays, separated by tabs. A row without a reason is an error. A name of `*` covers every finding of its file. An exemption is for an item whose purpose is not a use in code, such as a public constant that documents a bound and that another program reads from the documentation. An item kept "in case" does not belong there: the history keeps it. A row that matches no finding is a finding of its own, so the table shrinks as the code does. The table starts empty.

### D5: the order

1. **The count.** The tool and `make unused` land, and a first run lists the findings in the card's report. No crate changes in that card.
2. **The deletion.** A card of its own, or one for each crate, deletes each unused item and moves each test hook under `#[cfg(test)]` or a test feature. It ends each opt-out of the lint that it can, and lists what stays in the exemption table with its reason.
3. **The gate.** Once `make unused` passes on the tree, it joins AGENTS.md's gate line after `make strings-check`, and `make gates` runs it. A change to any crate reaches it in a narrow run, because the check reads every crate.

> Note 2026-11-29: the deletion landed on integration at 5f7b1493d, and `make unused` passes there. One row of the exemption table, `measure_by`, stays until a card in flight removes the item it covers. The check then joined AGENTS.md's gate line after `make strings-check`, and `make gates` runs it in that place.

### D6: the tool

The tool is a package of its own under `tools/unused/`, vtium-unused, a member of the workspace. It depends on one crate, the words check's vtium-strings, and reuses its lexer and its source tree. The tree gives the module each file is, the package it belongs to, the manifests' dependencies, the `use` declarations and the code that tests cover. It has no other dependency. It reads the source without building any crate, so the whole check takes about half a second. It is a package of its own rather than a second command of vtium-strings, because the two checks hold different rules and fail for different reasons, and each keeps its own tests and its own table.

## Consequences

### Positive

- An unused `pub` item of any crate shows up by name and place, and once the gate holds, no new one lands.
- Each opt-out of rustc's lint is listed with what it covers, so an opt-out that outlives its reason shows up.
- A test hook in shipped code shows up, so it can move behind `#[cfg(test)]` and out of the binary.
- The check takes about half a second and builds nothing, so it fits the gate line and a narrow run.

### Negative

- Matching by name misses an unused item whose name another item shares, such as a second `new` or `len`, so a pass is no proof that nothing is dead.
- A test hook needs a `#[cfg(test)]`, a test feature or an exemption row, which is more to write than a plain `pub fn`.
- The tool's parser of items and mentions is code vtium maintains, beside the words check's lexer that it reuses.

### Neutral

- vtium-strings exposes two more things for the tool: the byte ranges that its scan marks as tests, and each package's manifest dependencies.
- A contributor page, docs/contributing/unused.md, says what to do with each kind of finding.

## Alternatives Considered

- **rustc's `unreachable_pub` lint and `missing_docs`.** `unreachable_pub` flags a `pub` item that the crate does not export, which the existing lint then covers. It says nothing of an exported item that no other crate uses, which is the gap.
- **cargo-udeps or a similar cargo tool.** These find unused dependencies, not unused items.
- **rustdoc's JSON or an index from rust-analyzer.** Either resolves paths fully, so it would miss fewer items. rustdoc's JSON needs a nightly toolchain and lists items, not their uses, and rust-analyzer would add a large tool to the gates, while the words check already reads what this check needs.
- **A second command of vtium-strings.** Not taken: the words check and this check share only their reading of the source, which the dependency shares, while their rules, tables and tests differ.
- **Counting a test's use.** Not taken: an item that only tests name has no purpose in the shipped code, so the check reports it, and the hooks that tests need move behind `#[cfg(test)]` or into the table.
