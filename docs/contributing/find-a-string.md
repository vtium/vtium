# Find a string vtium shows

Every string of more than one word that vtium shows lives in a file named `words.rs`, beside the code that shows it. Each string there is a named item: a constant for a fixed text, or a small function for a text that takes values. Finding a string means finding its words.rs and the item in it. [What a words.rs holds](strings.md#what-a-wordsrs-holds) describes the file.

## Search for its words

Pick a few words that sit on one line of the screen, and search the words.rs files for them. When vtium starts with no keyboard, a notice says "No keyboard found. Connect a keyboard to type.":

```sh
rg -F -n 'No keyboard found' -g words.rs crates
```

```text
crates/vtium/src/notice/words.rs:20:pub const NO_KEYBOARD: &str = "No keyboard found. Connect a keyboard to type.";
```

`-F` reads the text as it is, so a bracket or a dot matches itself. `-g words.rs` limits the search to the words files. Search for a short run of words, because the screen wraps a long text over several lines, and the search cannot match across a line break.

The path names the crate and the part of it that shows the text. For example, `crates/vtium/src/notice/words.rs` holds the console's notices, and `crates/vtium/src/check/words.rs` what `vtium check-config` prints. The item here is `NO_KEYBOARD`, and its doc comment, on the line above, says when it shows.

A screen of the configuration editor comes from vtium-config, and [its own guide](https://github.com/vtium/vtium-config/blob/main/docs/contributing/find-a-string.md) finds the string there.

## When the text holds a number or a name

A text that takes values comes from a function, and the words.rs writes each value as a named placeholder in braces. The notice of the rescue key names the keyboard and the terminal, and this function writes it:

```rust
pub fn rescue(device: impl Display, to: &str) -> String {
    format!(
        "The rescue key sent keyboard {device} to {to}, the active screen, until the next boot. To keep the keyboard on {to}, add a rule for the keyboard in {conf_file}.",
        conf_file = vtium_settings::CONF_FILE
    )
}
```

So search for the words that stay the same, and let a pattern stand for each value:

```sh
rg -n 'sent keyboard \{\w+\} to' -g words.rs crates
```

`\{\w+\}` matches any placeholder, such as `{device}`. A name, a path or a key's name reaches a text the same way, as a value.

## When the search finds nothing

- **A configuration key's description** is in the key table, `crates/vtium-settings/src/keys.rs`. Search that file for the text.
- **A one-word label** may stay in the code that draws it. Search all of `crates/` for it with its quotes, as `rg -F '"Space"' crates`, which finds the name of the space bar in `crates/vtium-widgets/src/keys/mod.rs`.
- **A text of another program** is not here. vtium-config and [vtium-tools](https://github.com/vtium/vtium-tools) keep theirs in their own repositories, and a shell's login prompt belongs to the system.

## Find it from a page

[Troubleshooting](../troubleshooting.md) lists the messages that vtium shows, with the page that explains each one. When you know what happened but not the exact words, find the message there, and then search the words.rs files for a few of its words, as above.

## Find where the code uses it

Code names each item as `words::NAME`, so a search for that path finds each place that shows it:

```sh
rg -n 'words::NO_KEYBOARD' crates tools
```

```text
crates/vtium/src/app/turn.rs:60:            let line = crate::notice::words::NO_KEYBOARD;
crates/vtium/src/head/tests.rs:586:    head.add_notice(crate::notice::words::NO_KEYBOARD);
tools/tier2/src/notices.rs:82:    Ok(notice::words::NO_KEYBOARD.to_owned())
```

The first line is the console's own use. The last one is tier 2's, which draws the notice and compares the picture with a baseline, so a rewording moves that picture too.

## Browse every string

`make strings-review` writes `target/strings-review/index.html`, a page that lists every words item, with a search box. Open it in a browser to read the words of one screen together, or to find an item by any word it holds.

Next: [Edit the words vtium shows](strings.md). See also [Build and run vtium locally](build-and-run.md).
