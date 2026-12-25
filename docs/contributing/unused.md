# Finding code nothing uses

rustc warns about a private item that nothing uses, and the gate line makes that warning an error. A `pub` item of a library crate is different: another crate could use it, so rustc never warns, even when no crate in the workspace does. `make unused` finds those items, and the places where code turns rustc's warning off. [ADR-1515](../architecture/project/ADR-1515-vtium-fails-on-a-public-item-that-no-code-outside-tests-uses-and-on-each-opt-out-of-rustc-s-dead-code-lint.md) records the decision.

## Running it

`make unused` reads every `.rs` file under `crates/` and `tools/` and builds no crate, so it takes about half a second once the tool is built. It prints one line for each finding, as `path:line: kind: name`, and then a table of the findings by crate and kind:

```text
crates/vtium-settings/src/conf.rs:319: fn: edit_conf
crates/vtium/src/app.rs:919: method: App::set_power
crates/vtium-font/src/bounds.rs:11: allow(dead_code): struct Bound
```

It exits 1 when it finds anything. It is a gate of the gate line, after `make strings-check`, so a change to any crate or tool runs it.

## What it finds

| Kind | What it means | What to do |
|---|---|---|
| `fn`, `const`, `static`, `struct`, `enum`, `union`, `trait`, `type`, `method` | A bare `pub` item of a library crate, or a `pub` method or constant of an `impl Type` block, that no code outside tests names. | Delete it. If only tests call it, move it under `#[cfg(test)]`, or under the feature `test-hooks`, which only `[dev-dependencies]` turn on, when another crate's tests need it: `#[cfg(any(test, feature = "test-hooks"))]`, which the check reads as test code. |
| `allow(dead_code)`, `expect(dead_code)` | Code outside tests turns rustc's warning off for the item, field, variant or module the line names. | Delete what the warning was about, or put it under `#[cfg(test)]` when only tests need it. |
| `stale exemption` | A row of `tools/unused/exempt.tsv` that matches no finding. | Delete the row. |

A library crate is a package with a `src/lib.rs`. Its binaries' files are left to rustc, which already warns about them.

## What counts as a use

The check works by name. An item counts as used when its name appears in code outside tests, in its own crate or in a crate whose `[dependencies]` reach it. A use from a test does not count, so a function that only tests call is a finding. The one exception is a crate that only tests use, such as vtium-parse-recorder: a use from a test counts for its items.

- A function, type or constant is used where its name appears on its own or after a path, as in `fill()` or `config::fill()`.
- A method call can use a dot or a path. For example, `Grid::clear(&mut grid)` counts for `Grid::clear`. A path through a generic parameter can count for several types.
- Inside `impl Grid`, the check looks for `Grid::clear` in the same package when it sees `self.clear()` or `Self::clear(self)`. If that method exists, the call counts only for that type. Otherwise the check keeps other candidates because Rust can follow `Deref` to another type.
- A `use` line is not a use, so a `pub use` that re-exports an item keeps it only when some code names it. An alias, `use path::fill as refill`, makes each `refill` count for `fill`.
- A name inside a string of an attribute, as in `#[serde(default = "fill")]`, counts. So does a name inside a string of a `build.rs`, because a build script writes code that the crate includes.
- A function that only calls itself is not used.

The check skips trait implementations, a binary's `main`, generated files, and items under `#[cfg(doc)]` or `#[cfg(doctest)]`. It also skips items that code outside Rust calls through `extern` or `#[no_mangle]`.

The check does not infer the type of a variable or field. A call like `grid.clear()` or `self.grid.clear()` can still hide an unused `Screen::clear`. Calls inside trait implementations also count for every possible receiver.

Before deleting a method, use your editor's Find All References on the definition. Check the receiver type at each call outside tests, including calls behind feature flags. If only tests call the method, follow the test rules above.

## Keeping an item that nothing uses

An item whose purpose is not a use in code, such as a public constant that documents a bound, goes in `tools/unused/exempt.tsv`. So does an item that a program in another repository uses, such as [vtium-config](https://github.com/vtium/vtium-config), because the check reads this repository alone. Each row holds the file's path from the top of the tree, the name as the finding prints it, and the reason the item stays, separated by tabs. A name of `*` covers every finding of the file. A row without a reason is an error, and a row that no longer matches a finding is reported, so the table shrinks as the code does. An item kept in case it is needed later does not belong there, because git keeps it.

## The tool

The tool is `tools/unused`, the package vtium-unused. It reads the source with the lexer and the source tree of the words check, `tools/strings`, which [Editing the words vtium shows](strings.md) describes. `cargo test -p vtium-unused` runs its own tests, which check each rule above on a small tree of two crates.
