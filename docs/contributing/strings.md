# Edit the words vtium shows

Every string of more than one word that vtium shows a person lives in a file named `words.rs`, beside the code that shows it. A screen's words can then be reworded in one file, without reading the code that draws the screen. `tools/strings/crates.tsv` lists the crates whose words have moved into words.rs files, which today are every crate under `crates/`, the console's own, vtium, included whole. `make strings-check` holds them to the rules below. [ADR-1514](../architecture/project/ADR-1514-every-string-of-more-than-one-word-that-vtium-shows-a-person-lives-in-a-words-rs-beside-the-code-that-shows-it.md) records the decision.

## What a words.rs holds

A crate's `src/words.rs` holds the words of the files at the crate's root. A module folder with screens of its own, such as the Flow tab's `src/edit/`, has a `words.rs` of its own. So the folder of a words.rs says which screen or command it serves. The file starts with a module comment that names those screens or commands.

Each string in it has three parts: a doc comment that says what it is for and where it shows, its name, and its text. The name says what the message says. A fixed text is a constant. A text that takes values is a small function, and each value is named inside the text, as `{n}` or `{key}`. A text that depends on a count writes each form in full. Two items of the Settings tab's words.rs show both forms:

```rust
/// Changed settings while no setting differs from the configuration as it
/// was loaded.
pub const NO_CHANGE: &str = "No setting has changed since vtium-config loaded the configuration.";

/// How many settings a section holds.
pub fn settings_count(n: usize) -> String {
    match n {
        1 => "1 setting".to_owned(),
        n => format!("{n} settings"),
    }
}
```

Code names each string as `words::NAME`, as in `words::NO_CHANGE`, so a search for that path finds every place that shows it. A test compares against the same item and never repeats the text. A rewording therefore moves only the snapshots and baselines, which show the screen as a person sees it.

A one-word label, such as a menu's title, a tab's name or a key's label, may stay in the code that draws it. Three tables keep their text in their rows, because several generated files read each row. ADR-1403's key table, `docs/architecture/platform/ADR-1403-keys.tsv`, holds what each key of vtium-config means and its label. vtium-settings' key table, `crates/vtium-settings/src/keys.rs`, holds each configuration key's description. ADR-1407's command table and options table, `docs/architecture/platform/ADR-1407-commands.tsv` and `docs/architecture/platform/ADR-1407-options.tsv`, hold each command's summary, detail and example and each option's meaning, which the command line's help, the cards and the man page show. To edit a command's help, edit its row in those two files, and not a words.rs.

## How the words read

Every word vtium shows a person follows the writing rules of ASD-STE100 Simplified Technical English (STE), Issue 9. That covers the words.rs items, the text columns of the three tables above, and vtium-settings' key descriptions. ASD gives the standard away free, from [its site](https://asd-ste100.org/about_STE.html) or [Zenodo](https://doi.org/10.5281/zenodo.23666005). [ADR-1520](../architecture/project/ADR-1520-the-words-vtium-shows-a-person-follow-asd-ste100-s-writing-rules-and-use-vtium-s-dictionary-of-terms-and-plain-words.md) records the decision.

The words come from vtium's own dictionary of terms and from plain words. The dictionary, [`tools/strings/dictionary.tsv`](https://github.com/vtium/vtium/blob/main/tools/strings/dictionary.tsv), lists each term that names a vtium thing, such as look, font set, head or draft. Each row gives the term, its one meaning, and the words not to use for it, so a text says "display" and never "monitor". Use a term only in the meaning its row gives. Every other word is a plain common word, used in one meaning. To add a term or change its meaning, change its row in the same pull request as the text that needs it, and review accepts or refuses the row. Two more columns, `config` and `code`, give the spelling that vtium's configuration and its code use for the thing today. A change to the words never renames a key or an identifier. A rename is a change of its own, and a renamed key brings a migration that lets vtium read the old spelling for one release.

Two allowances hold, and only these two:

- **A label is not a sentence.** Labels include a menu's or a tab's name, a key hint such as `[a] Add path`, a field name such as `Font set` and a column heading. A label may stay terse and drop an article or a verb. In `policy open: …`, the part after the label is a sentence.
- **vtium's terms and names are technical nouns.** The dictionary's terms, and names such as batch.conf, Save and each configuration key, command and file name, enter a text as STE's technical nouns and verbs do.

A text that needs anything else is a change to ADR-1520, and not a call made in the edit. Inside a sentence, these rules hold:

- One statement per sentence.
- At most 20 words in an instruction, and at most 25 in a description. A `{name}` and a key in brackets count as one word each.
- The active voice, and the imperative for an instruction: "Press [Ctrl+S] to save."
- An "it" or a "this" refers only to a noun in the same text, where nothing else could be meant. A sentence never opens with "It", and opens with "This" only before its noun, as in "This terminal".
- No noun cluster of more than three words.
- No "-ing" form of a verb. A word that only ends in "-ing", such as "during", is not one, and neither is a vtium name.
- The fact first, then the reason: "Save restarts no console. vtium does not read this folder."
- A name takes no article: "vtium", not "the vtium".

`make strings-check` holds three of these rules, in the crates and tables that `tools/strings/reworded.tsv` lists. A card that rewords a crate or a table adds it to that list in the same change. The check splits a text into sentences at a ".", "!" or "?" followed by a blank, and fails on a sentence of more than 25 words. It does not tell an instruction from a description, so review holds an instruction to 20. A label before a colon at the start of a text, of at most three words, does not count, as in `policy open: …`. The check also fails on a sentence that opens with "It", or with "This" or "That" directly before a verb such as "is", "means" or "can". It fails on a word or phrase from a row's `not` column in the dictionary, and names the term to write. Review holds the other rules.

## Edit the text

1. **Find the item,** as [Find a string vtium shows](find-a-string.md) describes. A command's help is a row of the two ADR-1407 tables instead, and `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config-widgets --test contract` writes the compiled tables again after an edit there.
2. **Edit only the text,** between the quotes. Keep each `{name}` as it is, and write a double quote inside the text as `\"`. Keep the text on one line, because the screen wraps it to its own width. A function that writes each form of a count in full has one text for each form, so edit each one.
3. **Run `make strings-check`.** It names each rule the edit breaks, as [What the check fails on](#what-the-check-fails-on) lists. A forbidden word, for example, prints the file, the line and what to write instead:

    ```text
    crates/vtium-config-tab-flow/src/words.rs:85: forbidden word: the text of words::ROAMING_ABOUT says "frit". Write "font set" instead (crates/AGENTS.md, "Strings on screen", rule 2).
    ```

    `cargo build` fails on a placeholder that names no value of its function. A constant takes no values, so a `{name}` added to a constant shows on screen as written.
4. **Look at it.** Build vtium-config and open the screen, as [Run vtium-config against a throwaway configuration](build-and-run.md#run-vtium-config-against-a-throwaway-configuration) describes. For the console's words, run the console on a VT or in tier 3's virtual machine, as the same page describes.
5. **Check the change and open a pull request,** as [Check a change before it lands](check-a-change.md) describes. That page says which snapshots and generated files to write again, and how.

## Reword many strings at once

To reword many texts in one sitting, edit them in a spreadsheet instead of in each words.rs. The export takes a snapshot of every text at one commit. You edit the snapshot while no code on your branch changes, and then the import applies every edit at once. Other work may go on in other worktrees meanwhile. The import refuses each row whose text has changed since the export, so an edit never lands on a text it was not written for.

1. **Cut a branch in its own worktree.** From the vtium checkout, run:

    ```sh
    git worktree add -b strings/<topic> ../vtium-strings-<topic> integration
    cd ../vtium-strings-<topic>
    ```

2. **Export the texts.** `make strings-export` writes every text to `target/strings/strings-<commit>.csv`, where `<commit>` is the short id of the commit the worktree has checked out, and prints that commit. The commit is also the point where the branch starts. `OUT=FILE` writes the file elsewhere, and then you name the commit with `COMMIT=` when you import. The file has a row for each text of every words item, and for each text in the text columns of the key, command and option tables above. A row has six columns:

    | Column | What it holds |
    |---|---|
    | `identifier` | The item's full path, as `vtium_config_tab_looks::forms::words::NAME`. When an item has more than one text, such as a function with a text for each form of a count, `#1`, `#2` and so on follow the path. A table's text is the table's path, the row's id and the column, joined by `#`. |
    | `describes` | The item's doc comment, or the table, row and column that hold the text. |
    | `text` | The text as the program sees it. An escape such as `\"` is the character it stands for, and each `{name}` and `{{` stays as the source writes it. |
    | `replacement` | Empty. Write the new text here. |
    | `criteria` | Empty. Write why the text changes, for your own reading or for a reviewer. The import never writes this column anywhere. |
    | `where` | The file and line of the text. The import ignores this column. |

3. **Edit the replacement and criteria columns in a spreadsheet,** such as LibreOffice Calc. Open the file as UTF-8 text with commas between the fields, and set every column to text, so that the spreadsheet reads a text such as `-` or `=` as text and not as a formula. Fill in `replacement` only on the rows you change. Keep each `{name}` of the text, and keep the text on one line. Save the file as CSV, under the same name. The import reads a byte order mark, CRLF or LF line ends, quotes around any field, and empty columns or rows at the end, as spreadsheets save them. A spreadsheet set to a language that writes a decimal comma, such as German, saves semicolons between the fields, and the import reads those too.
4. **Import the edits.** Run:

    ```sh
    make strings-import FILE=target/strings/strings-<commit>.csv
    ```

    The import first reads the commit from the file's name, or from `COMMIT=`. It prints which words.rs files and tables changed between that commit and the worktree, and how many of the file's rows sit in them. When you merge `integration` into the branch before the import, this line shows what the merge changed. Then the import writes each replacement in place of its text. In a words.rs, it writes a string literal of the same kind as the old one, and leaves every other byte of the file as it was. It prints a line for each row it applies. It refuses a row, and prints the reason, when the identifier names no text, when the source no longer says the row's `text`, or when the replacement drops or renames a `{name}`. The other rows still apply. Then the import runs rustfmt on each words.rs it changed, so that `cargo fmt --all --check` passes after a long text. Last, it runs `make strings-check`'s rules and prints what they find. It exits with 1 when it refused a row or a rule fails.
5. **Fix each refused row and each finding, and import again.** For a text that changed since the export, the refusal quotes what the source says now: copy that into the row's `text`, and check that the replacement still fits it. For a finding, change the row's replacement. Then run step 4 again with the same file. The import passes over the rows it has already applied, and lists them as already in place.
6. **Write the moved snapshots and baselines again.** The import moves no snapshot and no baseline. Run `make bless`. It writes the baselines of every store again in one pass: the snapshots of each tab, vtium-config's screens and acceptance test cases, and tier 1's missing baselines. It lists each baseline that moved as unapproved. Then it prints, store by store, the files that moved and the rows each unapproved list gained. A store that nothing moved takes one line. The last lines name the files outside any store that the run wrote, such as the key table's compiled tables and the page of keys. After an edit of ADR-1403's or ADR-1407's tables, run `make bless` a second time, because the first run writes the compiled tables that the tests are built from. Two stores fetch fonts the first time, so `make bless` runs them only when `STORES=` names them:
    - Tier 2's test cases: `make tier2` names each baseline that moved. Remove each moved baseline by hand, then run `make bless STORES=testcases-tier2`, which draws each missing baseline again and lists it as unapproved.
    - The specimens: `make bless STORES=specimens`.

    `make bless` leaves the design notes book alone, and `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-tui-review --test book` writes it. [Write the pinned text again, on purpose](check-a-change.md#write-the-pinned-text-again-on-purpose) lists the rest, such as the man pages.
7. **Commit.** Commit the words.rs files and tables first, and then the files that step 6 wrote, in a commit of their own. The review in step 8 reads the baselines through git, so it sees only what is committed.
8. **Review what moved.** The CSV is already the review of the words, so the baselines that only show your new texts need nobody to look at each one. Run:

    ```sh
    make words-review BASE=<commit> WORDS=target/strings/strings-<commit>.csv
    ```

    `<commit>` is the commit the export printed. The tool reads each baseline that moved since then. A text screen is words-only when every change on it is one of the CSV's new texts and its layout holds. A new text may wrap onto the next line of its column. The tool flags each screen whose layout moved. A flag names a line wider than the screen, a border that moved, or a text newly cut or ending in a new `…`. The flags also name a block with another count of lines, a line that is gone, and a footer or a row of key hints that moved. The tool writes four files to `target/words-review/`:

    | File | What it holds |
    |---|---|
    | `index.html` and `report.txt` | The flagged screens, each with its flags and its old and new lines. Then a sample of up to ten words-only screens, drawn with a seed that the report prints, so a second run draws the same sample. Then the baselines that need the picture sheet. |
    | `approvals.tsv` | The unapproved rows of the words-only baselines, in the form that `make picture-sheet APPLY=FILE` reads. |
    | `classes.tsv` | Every moved baseline, with its class and its flags. |

    Open `index.html`, and look at each flagged screen and each screen of the sample. Fix what a flag shows and go back to step 4. A sample screen that looks wrong means the check missed something, so look at every moved baseline on the picture sheet instead. When the sample looks right, the maintainer approves the words-only baselines: the maintainer, or the steering session for the maintainer, runs `make picture-sheet APPLY=target/words-review/approvals.tsv` and commits the lists in a baseline commit. A picture, such as one of tier 2's notice screens, stores no text that the check can read. Pictures and the baselines that are not words-only still go to the picture sheet: `make picture-sheet BASE=<commit> CHANGED=1`.
9. **Open a pull request.** Push the branch and open the pull request, as [Check a change before it lands](check-a-change.md#commit-the-change) describes.

## What the check fails on

`make strings-check` reads every `.rs` file under `crates/` and `tools/` with a lexer of its own, and builds no crate, so it takes well under a second. In the crates that `tools/strings/crates.tsv` lists, it fails on seven kinds of problem. Each line it prints names the file and line, the kind, and what to do.

| Kind | What it means | What to do |
|---|---|---|
| words outside a words.rs | A string literal of more than one word in code outside tests and outside a words.rs. | Move the text into the words.rs beside the code, and name it as `words::NAME`. |
| unused words item | No code outside tests names the item through `words::`. | Use the item, or remove it. |
| no doc comment | An item has no `///` comment, or a words.rs has no `//!` module comment. | Say what the text is for and where it shows. |
| unnamed placeholder | A text holds `{}`, `{:?}` or `{0}`. | Name the value, as `{n}` or `{key}`. |
| line break | A text holds a line break, or runs onto a second line of the source. | Keep it on one line. A text of several lines, such as a command's usage, is an array of lines. |
| repeated text | A test holds a literal equal to the whole text of a words constant of more than one word, in its own crate or in a crate its crate depends on. The message of an `expect` compares against nothing, so it never counts. | Compare against the words item. |
| forbidden word | A text holds a word or phrase that `tools/strings/forbidden.tsv` lists, matched as whole words in any case. | Write what the table says instead. |
| long sentence | In a crate or table that `tools/strings/reworded.tsv` lists, a sentence holds more than 25 words (ADR-1520 D4). | Split it into sentences of one statement each. |
| unclear opening | In a listed crate or table, a sentence opens with "It", or with "This" or "That" before a verb (ADR-1520 D4). | Name the thing the sentence is about. |
| dictionary word | In a listed crate or table, a text holds a word that a row of `tools/strings/dictionary.tsv` lists in its `not` column. | Write the row's term instead. |

A literal reads as words when it holds two words with blanks between them, and at least one of the two holds two letters in a row. A word is a run of letters, and a placeholder such as `{n}` counts as one. Punctuation may end the first word, as the comma of `"on, off"` does. So `"{n} settings"` reads as words, while `"Display"`, `"font-size"`, `"HDMI-A-1"` and `"{a} · {b}"` do not.

The check passes over a literal in an attribute, in `include_str!` or `env!`, and in an argument of `info!`, `debug!`, `trace!`, a panic, an assertion or `expect`. Those are read by a developer, not shown to a person. A literal that reads as words but is never shown ends its line with a marker comment and a reason. A font's style name that vtium looks for in a file is one such literal:

```rust
let style = "Bold Italic"; // not on screen: a style name matched in a font file
```

A test is held only to the words it can name. Those are the words of its own crate, of each crate that its crate's `Cargo.toml` names under `[dependencies]` or `[dev-dependencies]`, and of each crate that one of those names under `[dependencies]` in turn. So a test of the Fonts tab may hold the same text as a words constant of the Looks tab, because the Fonts tab does not depend on the Looks tab and its tests cannot name that constant.

A test is a file under a crate's `tests/`, `benches/`, `examples/` or `fuzz/` folder, a file named `tests.rs` or ending in `_tests.rs`, or anything under `#[cfg(test)]` or `#[test]`. A file whose first lines say it is generated is checked through its source.

## Adding a word to the forbidden list

`tools/strings/forbidden.tsv` has one row for each word or phrase: the word, what to write instead, and where the rule comes from, separated by tabs. Add a row whenever a word should go, and run `make strings-check` to find each text that still says it. A name in a text is not a word, so the check passes over the command `new-frit`, the option `--frit` and the file `NAME.frits/`. The list starts with book and chapter, from the maintainer's rule against literary words in the software. It also holds frit and frits, which [crates/AGENTS.md](https://github.com/vtium/vtium/blob/main/crates/AGENTS.md#strings-on-screen) replaces with "font set", and "the helper", which it replaces with "the font helper" or "the image helper".

## Moving a crate

A change that moves a crate's words into words.rs files adds the crate to `tools/strings/crates.tsv` in the same change. A crate whose words move in more than one change may be listed in part: a line such as `vtium/src/check` names a folder or file of the crate, and the check covers only that part until the crate's words have all moved. A line that starts with `!` names a part the check passes over, such as vtium-settings' key table, which keeps its text in its rows. The change rewords nothing, so no snapshot and no baseline moves. A snapshot that moves means a word changed, so find out why and put the word back. The tool is `tools/strings`, and `cargo test -p vtium-strings` runs its own tests, each of which plants one kind of problem in a small tree and checks that the check names it.

Next: [Check a change before it lands](check-a-change.md). See also [Find a string vtium shows](find-a-string.md).
