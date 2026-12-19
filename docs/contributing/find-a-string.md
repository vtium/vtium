# Find a string vtium shows

Every string of more than one word that vtium or vtium-config shows lives in a file named `words.rs`, beside the code that shows it. Each string there is a named item: a constant for a fixed text, or a small function for a text that takes values. Finding a string means finding its words.rs and the item in it. [What a words.rs holds](strings.md#what-a-wordsrs-holds) describes the file.

## Search for its words

Pick a few words that sit on one line of the screen, and search the words.rs files for them. The Flow tab of vtium-config says "These input devices go to the active terminal." beside its roaming inputs:

```sh
rg -F -n 'These input devices go' -g words.rs crates
```

```text
crates/vtium-config-tab-flow/src/words.rs:91:pub const ROAMING_ABOUT: &str = "These input devices go to the active terminal.";
```

`-F` reads the text as it is, so a bracket or a dot matches itself. `-g words.rs` limits the search to the words files. Search for a short run of words, because the screen wraps a long text over several lines, and the search cannot match across a line break.

The path names the crate, and the crate names the screen: `vtium-config-tab-flow` is the Flow tab. A module folder with screens of its own has its own words.rs, such as `crates/vtium-config-tab-flow/src/edit/words.rs` for the Flow tab's editor. The item here is `ROAMING_ABOUT`, and its doc comment, on the line above, says where it shows.

## When the text holds a number or a name

A text that takes values comes from a function, and the words.rs writes each value as a named placeholder in braces. The Fonts tab's filter line shows `3 fonts · 2 active`, which this function writes:

```rust
pub fn count(shown: usize, active: usize) -> String {
    let shown = fonts(shown);
    format!("{shown} · {active} active")
}
```

So search for the words that stay the same, and let a pattern stand for each value:

```sh
rg -n '\{\w+\} active' -g words.rs crates
```

`\{\w+\}` matches any placeholder, such as `{active}`. A name, a path or a key's name reaches a text the same way, as a value.

## When the search finds nothing

- **A key's label or meaning** in vtium-config's screens is a row of the key table, `docs/architecture/platform/ADR-1403-keys.tsv`. **A configuration key's description** is in `crates/vtium-settings/src/keys.rs`. Search those two files for the text.
- **A one-word label,** such as a menu's title or a tab's name, may stay in the code that draws it. Search all of `crates/` for it with its quotes, as `rg -F '"File"' crates`, which finds the File menu's title in `crates/vtium-config-widgets/src/frame/top.rs`.
- **The console's own words** have not all moved into words.rs files yet. `tools/strings/crates.tsv` lists the crates that have. The console's notices are in `crates/vtium/src/notice.rs`, and CONTRIBUTING.md's rule [Shown words live in a words.rs](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#rules-for-the-code) names the other files that still hold words. Search all of `crates/` for those.

## Find it from a snapshot

Tests keep a text snapshot of each of vtium-config's screens, as a plain text file. When you know the screen but not its exact words, search the snapshots for any words you remember:

```sh
rg -l -F 'These inputs type' crates/*/tests
```

Each file's name says the screen and the terminal's size, such as `crates/vtium-config-tab-flow/tests/snapshots/example-paths-roaming-100x30.txt`. Open the file and read the text at the place you saw it. Then search the words.rs files for a few of its words, as above.

## Find where the code uses it

Code names each item as `words::NAME`, so a search for that path finds each place that shows it:

```sh
rg -n 'words::ROAMING_ABOUT' crates
```

```text
crates/vtium-config-tab-flow/src/page/layout.rs:742:    for (i, line) in wrap(words::ROAMING_ABOUT, room, 3).into_iter().enumerate() {
```

Here the layout wraps the text onto at most three lines, so a longer text is cut short on screen.

## Browse every string

`make strings-review` writes `target/strings-review/index.html`, a page that lists every words item, with a search box. Open it in a browser to read the words of one screen together, or to find an item by any word it holds.

Next: [Edit the words vtium shows](strings.md). See also [Build and run vtium locally](build-and-run.md).
