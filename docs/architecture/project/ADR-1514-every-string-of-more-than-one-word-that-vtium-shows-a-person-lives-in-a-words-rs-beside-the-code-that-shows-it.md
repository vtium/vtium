---
contract: adr/v1
kind: decision
verb: constrain
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "the next thing I'd like to make sure is that all the strings for this work, I'd like to have a utility for editing the strings in code, or at least, a common location for these strings. the reason is that I think I might want to hand-author the phrasing of strings, and it's difficult to do this through subagents etc. This would be time I spend on my own. I could then alter the strings, commit them in my branch, run the make command to build a version of it, or at least, coordinate with you etc. I think it's just that overall, the strings make sense, they're just sort of clunky sometimes and it's easier to alter them myself if I can keep them in a place where 1) there's a description of what it's for, 2) where it's used 3) the actual string itself. I'd only edit the actual string itself"
    via: "the maintainer in conversation with the steering session, 2026-11-28, in the evening, as the steering session's decisions for that day record it"
  - operator: aaronsb
    level: directed
    said: "I'm comfortable with just editing a crate directly too. Opening them up in an editor or something and just...working through... would be fine enough"
    via: "the same conversation, 2026-11-28, after the steering session read the first request as one generated catalog file"
  - operator: aaronsb
    level: directed
    said: "mostly it's just organizing where they're at so I can find them consistently"
    via: "the same conversation, 2026-11-28"
  - operator: aaronsb
    level: directed
    said: "minmally, I could search for all files that say words.rs and contextually where they're at in the directory, I'd know what they go to. if words.rs files have a contract (a description of what that string does etc) that'd be even better. we can use comments etc in there to help. That sort of approach makes it easier for humans like me … to know what to edit"
    via: "the same conversation, 2026-11-28; the ellipsis is in the steering session's record of it"
  - operator: aaronsb
    level: directed
    said: "this likely should be a global pattern for vtium, not just vtium-config"
    via: "the same conversation, 2026-11-28"
  - operator: aaronsb
    level: directed
    said: "I think we can set that up as an issue for alpha 14"
    via: "the same conversation, 2026-11-28, on moving the words of check-config and the console, followed by \"but in this work, vtium-config, we'll establish the words pattern now\""
  - operator: aaronsb
    level: directed
    said: "Not a change exactly just avoid using literary phraseology in the actual software (like \"book\" or \"chapter\")"
    via: "the maintainer's answers on the review page of the night's calls, 2026-11-28, in the morning, as the steering session's decisions for that day record them"
  - operator: aaronsb
    level: guided
    said: "also 'n problem' 'it stops Save' is also correct, but could be worded better. 'config file would be invalid' seems like it could be worded better. ultimately, it's up to the operator get the the fonts onto the computer, so just maybe if the font is specified but can't be found, it could be as simple as 'to resolve this, make the font files available on this machine' or some sort of advice"
    via: "the maintainer in conversation with the steering session, 2026-11-28, in the evening, while trying an install on a laptop, as the steering session's decisions for that day record it"
  - operator: aaronsb
    level: directed
    said: "remember that this is for any computer. from a laptop to a raspberry pi to a beaglebone to a threadripper with 10 gpus in it"
    via: "the maintainer in conversation with the steering session, 2026-11-27, as the steering session's decisions record it, with its rule that vtium-config adds no heavy dependency"
  - evidence: "integration at c78246327, read 2026-11-28: vtium-config's crates hold ten files named words.rs, in vtium-config-core (src/ and src/preview/), vtium-config-tui (src/live/), and the Effects, Flow (src/ and src/edit/), Fonts, Looks (src/ and src/forms/) and Settings tabs, with about 690 public constants and functions between them. 19 more words modules are written inline as `mod words { … }` inside another file, 7 in vtium-config-core and 12 in vtium-config-tui. The code, tests included, names their items through a path that ends in `words::NAME` 1,160 times, and imports bare names from a words module once, in a test module of vtium-config-tui's save/mod.rs. vtium-config-core's words.rs says in its module comment that the TUI's words re-export it, but no re-export remains: vtium-config-tui names its items as `vtium_config_core::words::NAME`. The Help tab's words are constants in its topics.rs."
  - evidence: "the same tree, a scratch scan by this record's agent on 2026-11-28: it lexes each .rs file under crates/*/src outside files named tests.rs or *_tests.rs, outside a trailing `#[cfg(test)] mod` block, and outside words modules and generated files, and counts string literals that hold a run of two letters and are not a bare lowercase name, by a rule close to D5's. It finds 340 in vtium-config-tui, 103 in vtium-config-widgets and 170 in the six tab crates (Flow 82, Fonts 51, Help 25, Looks 8, Effects 2 and Settings 2), 1,375 in vtium-config-core, 130 in vtium-config, 150 in vtium-config-macro and 2,121 in the vtium crate, besides those passed to a debug or trace line, a panic or an `expect`. The counts are rough: they include fixture text and test helpers the scan could not tell apart."
  - evidence: "the same tree: the Settings tab's words.rs holds 27 items in 178 lines, among them `settings_count`, which writes \"1 setting\" and \"{n} settings\" in full, `matching_count` and one more function whose format strings hold a positional `{}`, and `NO_CHANGE`, one sentence, which the tab's right pane shows on one row at 100×30 and wraps onto two at 80×25, in the snapshot settings-changed-none. The tab's other files hold two literals that read as words, both in keys.rs: \"on, off\" and \"{}, or a file's name\". The tab's tests compare 12 text snapshots under tests/snapshots/."
  - evidence: "the same tree: the console's notices and the on-screen display's line are functions in crates/vtium/src/notice.rs, which return a `String` built by `format!`. vtium-settings' messages about vtium.conf and the head file are `Display` implementations in crates/vtium-settings/src/messages.rs (1,310 lines), whose module comment calls it the catalog of the head file's messages. CONTRIBUTING.md's code rule \"Shown words live in a catalog\" names those two files as the only place a shown string is written, and lists check-config's lines from the configuration reader, the frit reader and the memory budget, the head file outcome's lines and `vtium --help`'s usage lines as exceptions still to move. The console logs through the `log` crate, 67 info, 168 warn, 29 error and 24 debug calls in crates/vtium/src."
  - evidence: "the same tree: `grep -rn 'tr!(' crates` finds no marker of ADR-1402 D2, so no message is marked for translation yet, and ADR-1402 D12's slices have not started."
  - evidence: "the same tree: crates/vtium-config-widgets/src/contract/text.rs (386 lines) is generated from ADR-1403's key table and interface tree by the test `the_compiled_tables_match_the_tsvs` in crates/vtium-config-widgets/tests/contract.rs, and `VTIUM_CONFIG_BLESS=1` writes it again. The key table, docs/architecture/platform/ADR-1403-keys.tsv, holds 306 rows, and each row's `means` and `label` are text the action bar, F1 and the Help tab show. vtium-settings' key table, crates/vtium-settings/src/keys.rs, holds each key's description, from which config.md, the man pages and vtium.conf.example are generated."
  - evidence: "the same tree: vtium-config's 151 screen goldens under crates/vtium-config/tests/screens/ are all listed in its provisional.tsv, and `VTIUM_CONFIG_BLESS=1` writes a provisional one again; each tab crate's tests compare text snapshots under its tests/snapshots/, which `VTIUM_CONFIG_BLESS=1` writes again (Effects 11, Flow 90, Fonts 11, Help 12, Looks 25, Settings 12)."
  - evidence: "rustdoc 1.100.0 on this machine, 2026-11-28: `rustdoc --output-format json` stops with \"the -Z unstable-options flag must be passed to enable --output-format=json\", so rustdoc's JSON needs a nightly toolchain. rust-toolchain.toml pins the gates to 1.99.1, a stable release. Cargo.lock names syn 2.0.119 and 3.0.9 only as dependencies of procedural macros."
  - evidence: "the minspec binary that the gate line's size report built on 2026-11-28 at integration 8e15c0558 is 4,410,976 bytes, 45,472 bytes under tier 3's budget of 4,456,448 bytes (`BINARY_BUDGET` in tools/tier3/t3_impl.py). The release profile, which minspec inherits, links with `lto = true` and one codegen unit (ADR-1513's basis)."
  - precedent: ADR-1402
  - precedent: ADR-1403
  - precedent: ADR-1513
  - precedent: ADR-1505
  - precedent: ADR-1200
amends:
  - "ADR-1402#D2: a message is marked where the code uses it"
  - "ADR-1402#D12: the work, in slices"
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "words.rs, with tr! inside [every string lives in its crate's words.rs, each wrapped in ADR-1402's tr! marker, so gettext translation still works with the English as the key; ADR-1514 amends ADR-1402's 'no catalog modules']"
    via: the steering session's question in conversation, 2026-11-28 evening, answered by choosing the recommended option
    covers: [this reverses a rule you set]
  - operator: aaronsb
    said: "minmally, I could search for all files that say words.rs and contextually where they're at in the directory, I'd know what they go to. if words.rs files have a contract (a description of what that string does etc) that'd be even better"
    via: in conversation, 2026-11-28 evening (decision 159)
    covers: [where the words live, one name in many folders]
  - operator: aaronsb
    said: "I think this direction is sort of a 'best of both worlds' - they look like strings that can be translated, but they're in a crate so they're easy to find"
    via: in conversation, 2026-11-28 evening, after choosing words.rs with tr! inside
  - operator: aaronsb
    said: "I'm not even sure we need it this way, because I'd want it to be able to round trip back into the code. [on the report of make strings]"
    via: the steering session's questions in conversation, 2026-11-28 evening
    covers: [the report]
  - operator: aaronsb
    said: "Both rules [the literal rule and tests naming a words item]"
    via: the steering session's questions in conversation, 2026-11-28 evening
    covers: [the check]
  - operator: aaronsb
    said: "As proposed [warn and error lines in; info, debug, trace, panics and tests out; the key tables keep their text]"
    via: the steering session's questions in conversation, 2026-11-28 evening
    covers: [which strings are in]
  - operator: aaronsb
    said: "The main menu items (like the literal 'File' string) can probably remain in the frameworks as needed. it's more about the strings that are more than a label that I'm concerned about [answered to the counts probe]"
    via: the steering session's questions in conversation, 2026-11-28 evening
  - operator: aaronsb
    said: "the naming rule sounds more realistic. I want to not overbuild [a words item's name says what its message says, rather than a comment at each use that a linter keeps in step with the text]"
    via: in conversation, 2026-11-28 evening
  - operator: aaronsb
    said: "I think we can set that up as an issue for alpha 14. … but in this work, vtium-config, we'll establish the words pattern now"
    via: in conversation, 2026-11-28 evening
    covers: [the order]
  - operator: aaronsb
    said: "land it [the ADR-1514 note: the words check's list may name part of a crate]"
    via: the maintainer's answer to decision list item in conversation, 2026-12-02 morning
status: accepted
date: 2026-11-28
deciders:
  - aaronsb
related:
  - ADR-1402
  - ADR-1403
  - ADR-1513
  - ADR-1505
  - ADR-1200
  - ADR-1201
  - ADR-1206
---

# ADR-1514: Every string of more than one word that vtium shows a person lives in a words.rs beside the code that shows it

## Summary

- **Decided:** Every string of more than one word that vtium, vtium-config or one of vtium's other programs shows a person lives in a file named `words.rs`, beside the code that shows it, and nowhere else (D1). A crate's `src/words.rs` holds the words of the files at the crate's root, and a module folder with screens of its own has a `words.rs` of its own, so a search for the file name finds every one and its folder says what it belongs to (D1). Each string is a named constant, or a small function whose arguments are named inside its text. Each carries a doc comment that says what it is for and where it shows, and the file's module comment names the screens it covers (D2). Code names a string as `words::NAME`, so a plain search by that path finds every place it is used (D2). The convention covers screens, command-line output, notices, the on-screen display, the panic screen, the login and boot lines, check-config's messages, and warn and error log lines. Info, debug and trace lines, panic messages and tests stay where they are. A one-word label, such as a menu's title, a tab's name or a key's label, may stay in the code that draws it. ADR-1403's key table and vtium-settings' key descriptions keep their text in their own tables (D3). No report lists the strings, because the words.rs files are the code and the place a person edits them (D4). `make strings-check`, a gate of its own, fails on a string of more than one word outside a words.rs, an item nothing uses, an item with no doc comment, an unnamed placeholder, a line break inside an item, a test that repeats a string's whole text, and a word the words rule forbids (D5). The tool is a Rust crate under tools/ with no dependency, and it reads the source with a lexer of its own (D4, D5). A words.rs of constants costs the console nothing, and a function costs what the `format!` it replaces costs, so each card that moves the console's words keeps the minspec binary within 2 KiB of its size before the card (D6). A contributor page gives the maintainer's loop: edit the text in a words.rs, run `make strings-check`, see it with `make tui-demo` or a build, write the snapshots again in a commit of their own, and commit (D7). The move starts with a pilot on the Settings tab, then one card for each of vtium-config's crates in alpha.13, then check-config's messages, then the console's own words (D8). This record amends ADR-1402: a translated message is marked with `tr!` inside its words.rs rather than in the code that shows it, and ADR-1402's slice that takes the catalogs apart is dropped (D9).
  > Edited 2026-11-28: the maintainer answered the probes (`considered`). On the report the maintainer said "I'm not even sure we need it this way, because I'd want it to be able to round trip back into the code", and on labels "The main menu items (like the literal 'File' string) can probably remain in the frameworks as needed. it's more about the strings that are more than a label that I'm concerned about". The title ended "and a report lists them all". The line said that every string a person reads lives in a words.rs, that the report lists the key tables' text, and that `make strings` writes a report of every string with its comment, its text and each place it is used, as `path:line`.
- **Trades away:** A string sits in a different file from the code that decides to show it, so a reader of a screen's code follows `words::NAME` to read the text. ADR-1402 D2 decided this trade the other way on 2026-11-05, at the maintainer's direction. About 2,000 literals move in vtium-config alone, by a rough count, across about a dozen cards, and each card touches most files of its crate. The check's rule for what reads as words is a heuristic, so a literal that holds words but is not shown needs a marker comment. A one-word label may stay in the code that draws it, so a person rewords such a label there. The tool is code that vtium keeps itself, about a thousand lines by this record's estimate.
  > Edited 2026-11-28: the maintainer let one-word labels stay with their framework (`considered`). The line said "a one-word lowercase label slips past it".
- **One-way?** No. The words stay Rust constants and functions, so moving them back beside their code is a mechanical change, and nothing outside the tree depends on where they are. The costly part is the move itself, done once.
- **Probes:**
  - *Confident (where the words live):* every string lives in a words.rs of Rust constants and functions, edited in place, and no generated catalog file is built (D1). Lean: words.rs, because you said you are comfortable editing a crate directly, the compiler checks each named argument, and the text sits in the file a jump from its use leads to. A catalog would need a generator, a format of its own and a "where used" column that changes whenever code moves. Is words.rs the form you want? (Answered 2026-11-28: words.rs, with ADR-1402's marker inside; see `considered`.)
  - *Not confident (this reverses a rule you set):* ADR-1402 D2 says "No catalog modules", from your direction of 2026-11-05 to prefer gettext's model, where a string stays in the code wrapped in a marker. This record brings back one file of words per folder, with ADR-1402's marker inside it once the marker exists (D9). Lean: yes, because your words of 2026-11-28 ask for one place to find and edit, and gettext still finds each message by its English text wherever the marker sits. Do you want this, knowing it reverses that rule? (Answered 2026-11-28: yes, words.rs with `tr!` inside; see `considered`.)
  - *Not confident (one name in many folders):* a words.rs sits in each module folder that shows words, rather than one words module for each crate split into `words/` files (D1). Lean: a words.rs in each folder, because your search for words.rs then finds every file, and the folder says which screen it serves. Is a words.rs in each folder what you want, or one for each crate? (Answered 2026-11-28: a words.rs in each folder; see `considered`.)
  - *Not confident (the report):* `make strings` writes a plain text file, `target/strings/strings.txt`, with each string's `path:line`, and it is not committed (D4). Lean: plain text, because an editor or a terminal opens a `path:line` with one click, and a committed copy would conflict on every branch that moves code. Do you want a page instead, or a committed file? (Answered 2026-11-28: no report, because the words.rs files are where a person edits; see `considered` and D4.)
  - *Not confident (the check):* a literal reads as words when it holds two letters in a row and a space, or a capital letter before a lowercase one. A literal that reads as words but is not shown carries `// not on screen: <why>`. A test names a words item instead of repeating its text, so an edit of the text moves only snapshots and goldens (D5). Lean: these rules, because they catch the strings that need rewording with few marker comments. Is a test that repeats a text a failure you want? (Answered 2026-11-28: both rules; see `considered`. The literal rule now counts only a literal of more than one word, D5.)
  - *Not confident (which strings are in):* warn and error log lines are in, and info, debug and trace lines, panic messages and tests are out. ADR-1403's key table and the key descriptions in vtium-settings keep their text in their tables, and the report lists them beside the words.rs files (D3). Lean: these, because a warn or error line is what an operator reads after a failed start, and a table row is one entry that several generated documents read. Should info lines or the tables' text move too? (Answered 2026-11-28: as proposed; see `considered`.)
  - *Not confident (counts):* in vtium-config, a text that depends on a count is a function that writes each form in full, such as "1 setting" and "{n} settings" (D2). ADR-1402 D2 writes a count as a label and a number in every message it translates, which today means the console's. Lean: each form in full in vtium-config until ADR-1402's sixth slice translates it, and a label and a number in the console. Is that split what you want? (Answered 2026-11-28 with a rule for labels: a one-word label, such as a menu's title, may stay in the code that draws it, D3 and D5. The counts stand as proposed; see `considered`.)
  - *Confident (the order):* the Settings tab first, then the rest of vtium-config one crate at a time in alpha.13, then check-config's messages and vtium-settings' messages, then the console's own words, in alpha.14 (D8). Lean: this order, which you gave. Is the Settings tab the pilot you want?
- **Inversion:** Between the words written where the code uses them, ADR-1402's rule, and every word in one catalog file apart from all code, the first reading of the maintainer's request. vtium keeps each crate's words in files named words.rs beside the code they serve: one place to find, still one jump from each use.

## Context

The maintainer wants to reword the strings vtium shows people, by hand and on their own time, because many of them are "sort of clunky" (`basis`). The maintainer's own tries show what that means. On 2026-11-28 a problem on vtium-config's Problems list read correctly but said nothing about what to do, and the maintainer asked for words such as "to resolve this, make the font files available on this machine". The same morning the maintainer asked that words such as book and chapter stay out of the software.

To reword a string, a person needs three things for each one: what it is for, where it shows, and the text, of which only the text is edited (`basis`). Today they are in many shapes. vtium-config keeps many of its words in ten files named words.rs and 19 inline `mod words { … }` blocks, but a rough count finds about 2,000 more literals that read as words in its crates' code, and the Help tab keeps its words as constants in topics.rs. The console keeps its notices in notice.rs and vtium-settings keeps the head file's messages in messages.rs, both catalogs that CONTRIBUTING.md names. The console's other words, check-config's lines among them, are literals in the code (`basis`). Nothing lists them all, and nothing stops a new literal.

ADR-1402 decided how vtium translates its text. Its first draft kept every message in a catalog module of its crate. On 2026-11-05 the maintainer asked for gettext's model instead, where a message stays in the code wrapped in a marker, and ADR-1402 D2 retired the catalog modules. None of ADR-1402's slices has been built: no `tr!` marker exists, notice.rs and messages.rs are still catalogs, and CONTRIBUTING.md still asks for them (`basis`). The maintainer's request of 2026-11-28 asks for the opposite of D2's last bullet, a predictable place for every string. D9 says how the two decisions fit together.

The maintainer first asked for one catalog file with a tool that writes where each string is used. Later in the same conversation the maintainer said that editing each crate's files directly is enough, and that a file name to search for, a folder that says what it belongs to, and a comment for each string are what make the strings findable. The maintainer also asked that the pattern hold for all of vtium, and that vtium-config establish it in alpha.13 while the rest follows in alpha.14 (`basis`).

## Decision

### D1: where the words live

- **One file name.** Every string a person reads, as D3 defines it, lives in a file named `words.rs`, and nowhere else. A words module is always its own file, never an inline `mod words { … }`, and never under another name such as `messages.rs` or `topics.rs`. `find crates -name words.rs` lists every one.
- **Beside the code it serves.** A crate's `src/words.rs` holds the words of the files at the crate's root. A module folder whose code shows words of its own, such as vtium-config-tab-flow's `src/edit/`, has its own `words.rs` in that folder. A file at a crate's root whose words outgrow the crate's words.rs moves into a folder of its own, and its words move with it. So the folder of a words.rs says which screen or command it serves, as the maintainer asked. A words.rs aims at the size ADR-1513 D2 sets for any file.
- **One definition.** Each string is defined once, in the words.rs of the code that shows it. Where two crates show the same text, the crate that the other depends on defines it, and the other names it by its full path. A words.rs never re-exports another module's words, so a string has one path.
- **Rust, edited in place.** A words.rs is ordinary Rust: constants and small functions. No file is generated from another, and no build script runs. A person edits the text between the quotes and leaves the rest.

### D2: what a string looks like

Each string in a words.rs has three parts, the three the maintainer named: a doc comment that says what it is for and where it shows, its name, and its text. Where it is used is not written by hand: a search for `words::NAME` finds each use, so it never goes stale.

> Edited 2026-11-28: the maintainer dropped the report (D4). The sentence said that the report of D4 finds where each string is used.

**A name says what its message says.** A words item's name describes the message, such as `SAVE_STOPPED_ASK_ANYWAY` or `font_missing`, never a number or a position, so a reader of the code that uses it knows what the screen shows without opening the words.rs. An editor's hover shows the item's text and its doc comment at each use. A call site may carry a short comment, written by hand, on why it shows that message. No comment repeats the text, and no tool copies the text to its uses, because each copy would be one more place to change and to keep true.

> Edited 2026-11-28: the maintainer chose this naming rule over a comment beside each use that a linter keeps in step with the text ("the naming rule sounds more realistic. I want to not overbuild").

Two items of the Settings tab's words.rs, with its module comment and without its References block, show the form:

```rust
//! What the Settings tab says on screen: its titles and counts, the marks
//! beside a value, the hints along the foot, the full help F1 opens, and
//! the names of the changes it makes, which the message line and Undo show.

/// Changed settings while no setting differs from the configuration as it
/// was loaded.
pub const NO_CHANGE: &str = "No setting has changed since the configuration was loaded.";

/// How many settings a section holds.
pub fn settings_count(n: usize) -> String {
    match n {
        1 => "1 setting".to_owned(),
        n => format!("{n} settings"),
    }
}
```

- **A constant or a small function.** A fixed text is a `const` of type `&str`. A text that takes values is a function whose parameters are its arguments. The function holds only the choice between its own wordings and the formatting of its arguments. The code that decides whether to show the text stays outside the words.rs. A function may join other words of the same file, such as the items of a list with "and".
- **Named arguments.** Every placeholder in a text is named, `{n}` or `{key}`, never `{}` or `{0}`, so a person editing the text sees what goes where. Rust's inline format arguments make the compiler check each name, so a misspelled argument fails the build.
- **Whole texts.** A choice between wordings is two texts, never a sentence built from pieces, as CONTRIBUTING.md already asks. In vtium-config, a text that depends on a count writes each form in full, as `settings_count` does. In a message that ADR-1402 translates, a count is a label and a number, as ADR-1402 D2 decides.
- **One paragraph.** A text holds no line break. The screen wraps it to its own width, as the Settings tab wraps `NO_CHANGE` in its right pane at 80×25, and the source keeps it on one line, as crates/AGENTS.md asks of source. A text of several lines, such as a command's usage, is an array of lines.
- **A comment that is its contract.** Each item's doc comment says what the text is for and where it shows, in the words of crates/AGENTS.md's "Strings on screen". The file's module comment says which screens or commands the file covers. A comment that names a decision record does so in its References block, as crates/AGENTS.md's code comments rule asks.
- **Named through the module.** Code reaches a string as `words::NAME`, after `use crate::words;`, `use super::words;` or the crate's own path, never by importing the bare name. A search for `words::NAME` then finds every use.
- **Tests name the item.** A test that checks a string compares against the words item, as in `assert!(screen.contains(words::NO_CHANGE))`, and never repeats the text. So an edit of the text moves only the snapshots and goldens, which hold the screen as a person sees it.

### D3: which strings are in

The convention covers every vtium crate that puts words on a screen or in a message a person reads.

- **In:** vtium-config's screens, frame, sheets, menus, Help and F1, and every command's output and error. check-config's messages, which vtium-config's Problems list shows too. The console's notices, its on-screen display, its panic screen, its login and boot lines, and `vtium --help`. The words the helper programs and vtium-clipboard print. Log lines at warn and error level, which an operator reads in the journal after a failed start, as crates/AGENTS.md already counts them. The text of an error type in any crate, where a person can read it.
- **Out, because a developer reads them:** log lines at info, debug and trace level, which describe what vtium does for someone tracing a start. Panic, `unreachable!` and `expect` messages, and the messages of assertions, which state a broken invariant beside the code that holds it. Test code, fixtures and the scenario files.
- **Out, because they are not words:** the configuration's own syntax, keys, values, file names, paths, commands, escape sequences and device names, which enter a text as an argument's value.
- **Labels may stay with their framework:** a one-word label, such as a menu's title ("File"), a tab's name or a key's label, may stay in the code that draws it. The record is about strings that say more than a label, which are the ones a person rewords. The check of D5 counts a literal as words only when it holds more than one word, so it does not flag a single word. A one-word label may still go in a words.rs where its code already uses one.
  > Edited 2026-11-28: the maintainer said "The main menu items (like the literal 'File' string) can probably remain in the frameworks as needed. it's more about the strings that are more than a label that I'm concerned about" (`considered`). The record had no such bullet, and its **In** bullet covered every menu's words.
- **In their own tables:** ADR-1403's key table, `ADR-1403-keys.tsv`, keeps each key's `means` and `label`. A row is one key's meaning in one state, and the navigation module, the exhaustive walk, F1, the Help tab and the action bar all read the same row, so splitting its text from the row would make two files say one thing. vtium-settings' key table, `keys.rs`, keeps each key's description beside its type, default and bounds, because config.md, the man pages, vtium.conf.example and the Settings tab's help are all generated from that one entry. A person rewords these in their table and runs the command that writes the generated files again (D7).
  > Edited 2026-11-28: the maintainer dropped the report (D4). The bullet ended "The report of D4 lists both tables' text beside the words.rs files."
  > Note 2026-12-08: ADR-1407 is accepted, and the command table is a third table that keeps its own text. vtium-config's command tree, `ADR-1407-commands.tsv`, holds each command's `summary`, `detail` and `example`, and `ADR-1407-options.tsv` holds each option's `means`. The command line's help, the cards, the man page and the completions read each row, so a person rewords a command's help in these two files, not in a words.rs, and runs the tests that write the compiled tables again. The words around the help, such as the usage errors, stay in words.rs.
- **Out of this record:** the documentation site and the man pages' own prose, which docs/AGENTS.md governs.

### D4: the tool, and no report

> Edited 2026-11-28: the maintainer said of the report "I'm not even sure we need it this way, because I'd want it to be able to round trip back into the code" (`considered`). D4 was headed "the report, `make strings`". It said that `make strings` writes `target/strings/strings.txt`, a report for reading through that is not committed. The report listed every words.rs by crate and folder, and each item with its `path:line`, its name, its doc comment, its text and each place code outside tests uses it. After them came the text columns of both key tables and every literal marked `// not on screen`. The bullets on how the tool reads the source and on its dependencies stand.

> Note 2026-11-30: decision 187 adds `make strings-review`, from the maintainer's "the review page could be invoked the same way we might review all the capabilities of vtium". It writes a page under target/strings-review/ that is not committed and is made again from the code each time. The page is a way to find a string, not a copy to edit: each item shows its words.rs file and line, its id to search for, and where it is shown, so a person edits the words.rs itself (decision 189: no AI in the loop). The page holds what the bullets below say a person finds by searching, and it keeps the round trip in the code that D4's edit asked for. docs/contributing/find-a-string.md says how to use it.

- **No report.** vtium makes no list of its strings for reading. The words.rs files are the code, and they are where a person reads and edits the words. A copy of them in a report could not be edited back into the code, so it would only be one more file to read. A person finds a string by its words.rs and its folder, or by searching the words.rs files for a few words of its text, and finds where code uses it by searching for `words::NAME`. A tool that exports the words for editing elsewhere and imports the edits back into the words.rs files can come later, if the maintainer asks for one.
  > Note 2026-12-16: the maintainer asked for it, and make strings-export and make strings-import round-trip the texts through one CSV file (docs/contributing/strings.md).
- **How it finds the uses.** The check of D5 needs to know which words items code uses and which literals sit in tests, so the tool reads the source itself. rustdoc's JSON would give the items and their docs but not where they are used, and it needs a nightly toolchain, while the gates build on stable (`basis`). rustc has no stable output of where an item is used, and an index built by rust-analyzer would add a tool. So the tool lexes each `.rs` file under `crates/` and `tools/` with a lexer of its own for Rust's tokens: comments, string literals of every kind, character literals and lifetimes, identifiers and paths. It finds each path that ends in `words::NAME` and resolves which words.rs it means from the file's own position and its `use` lines: `crate::words`, `super::words`, a crate's name, or a module path. A use inside a test, as D5 defines it, does not count as a use.
- **No dependency.** The tool is a Rust crate under `tools/strings/`, a member of the workspace, with no dependency, as vtium's own tools are Rust. syn would parse more fully, but it would make the tool depend on it, and the tool needs only tokens. The tool reads the source without building any crate, so it runs in a second or two.

### D5: the check, `make strings-check`

`make strings-check` runs the tool of D4 as a check and fails, naming each `path:line`, on any of these in the crates it covers:

1. **A string of more than one word outside a words.rs.** A string literal in code outside tests that reads as words. A literal reads as words when it holds more than one word: two words with a space between them, at least one of which holds two letters in a row. A word is a run of letters, and a `{…}` placeholder counts as one. A comma or another punctuation mark may end the first word, and escape sequences are taken out first. So `"No setting has changed."`, `"on, off"`, `"{n} settings"` and `"{a}, and {b}"` read as words, while `"Display"`, `"File"`, `"font-size"`, `"q.view"`, `"HDMI-A-1"`, `"NO_COLOR"`, `"/usr/bin/vtium-config"` and `"{a} · {b}"` do not. The check does not flag a single word, because a one-word label may stay in the code that draws it (D3). The check passes over a literal in an attribute, in `include_str!` or `env!`, and as an argument of `info!`, `debug!`, `trace!`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`, an assertion macro or `expect`. It passes over a literal whose line ends with the comment `// not on screen: <why>`, such as a font's style name that vtium matches in a file.
   > Edited 2026-11-28: the maintainer let one-word labels stay with their framework, and dropped the report (`considered`). The item was headed "A string outside a words.rs". A literal read as words when, with its placeholders and escape sequences taken out, it held two letters in a row, and either a space or a capital letter followed by a lowercase letter, so `"Display"` read as words. The item ended "and the report lists each one".
2. **A words item nothing uses.** An item that no code outside tests names through `words::`.
3. **A words item with no doc comment,** or a words.rs with no module comment.
4. **An unnamed placeholder,** `{}`, `{:?}` or `{0}`, in a words item's text.
5. **A line break** inside a words item's text.
6. **A test that repeats a text.** A string literal in a test equal to the whole text of a words constant of its own crate, or of a crate that its crate depends on. Those crates are the ones its crate's `Cargo.toml` names under `[dependencies]` or `[dev-dependencies]`, and those that each of them names under `[dependencies]` in turn, which the tool reads from the manifests itself.
   > Edited 2026-11-29: the steering session made the call, because a test cannot name a words item of a crate its crate does not depend on, so D2's rule that tests name the item can hold only for the crates it reaches. The check had flagged a test of the Fonts tab that repeated a text of the Looks tab, which the Fonts tab does not depend on. The item read: "A string literal in a test equal to the whole text of a words constant."
7. **A word the words rule forbids.** `tools/strings/forbidden.tsv` lists each word or phrase, what to write instead, and where the rule comes from. It starts with book and chapter, from the maintainer's rule of 2026-11-28 against literary words, frit and frits, which crates/AGENTS.md's rule 2 replaces with font set, and "the helper", which its rule 3 replaces with the font helper or the image helper. The check matches whole words in any case in each words item's text. The maintainer adds a row whenever a word should go.

Where a test is: a file under a crate's `tests/`, `benches/`, `examples/` or `fuzz/` folder, a file named `tests.rs` or ending in `_tests.rs`, and any item under `#[cfg(test)]`. A generated file, one that says so in its first lines, is checked through its source.

- **The crates it covers.** `tools/strings/crates.tsv` lists the crates whose words have moved, one a line. The check covers only those, so it passes from the pilot on, and each card of D8 adds its crate in the same change as the move.
  > Edited 2026-11-28: the maintainer dropped the report (D4). The bullet ended "The report lists every words.rs, whether its crate is listed or not."
  > Note 2026-12-02: a crate whose words move in more than one card, as crates/vtium's do, may be listed in part. A line of `crates.tsv` may name a part of a crate, such as `vtium/src/check`, and the check then covers only that part until the crate's words have all moved, when the line names the crate again. A line that starts with `!` names a part of a listed crate that the check passes over: vtium-settings' key table, which keeps its text in its rows (D3), and its table of bounds, whose text only the crate's README shows.
- **A gate of its own.** `make strings-check` joins AGENTS.md's gate line after `docs/scripts/coverage`, and `make gates` runs it. A change to any crate reaches it in a narrow run, because the check reads every crate and no crate's tests run it. The tool's own tests, with a planted defect of each kind above, run with the workspace's tests.

### D6: what the console pays

The console's minspec binary has 45,472 bytes left under tier 3's budget (`basis`, ADR-1200 D19). The move changes where the words are written, not what the compiler generates for them.

- **A constant costs nothing.** A `const` of type `&str` is the same bytes in the binary as the literal it replaces, and each use compiles to the same load.
- **A function costs what its `format!` cost.** A words function keeps the form the message has today: a `format!` that returned a `String` stays one that returns a `String`, and a `write!` into a formatter, as in a `Display` implementation, becomes a function that takes the formatter, so no message gains an allocation. The release profile links with LTO and one codegen unit, so a function called once is inlined and compiles to the code it replaced, and a function called from several places is one body where there were several. A words.rs holds no code that can panic, so it adds no file path to the panic locations the binary carries.
- **The proof.** Each card that moves the console's or vtium-settings' words measures the minspec binary before and after, and it grows by at most 2,048 bytes, the allowance ADR-1513 D1 gives a module split, which a move into words.rs resembles. Growth past it means the code generation changed, and the card finds out why before it merges.

vtium-config's words do not reach the console, which links no vtium-config crate (ADR-1513's basis).

### D7: the maintainer's loop

A contributor page, `docs/contributing/strings.md`, in the site's "For contributors" menu and in the root AGENTS.md's "Where to look" table, gives the loop. The pilot of D8 writes the page once the tool exists. It says:

1. **Find the string.** Open the crate's words.rs, found by `find crates -name words.rs` and by its folder, or search the words.rs files for a few words of the text, as `grep -rn 'has changed' crates --include=words.rs` does. For a key's help, open the row of ADR-1403's key table or the key in vtium-settings' key table.
   > Edited 2026-11-28: the maintainer dropped the report (D4). The step offered to read the report that `make strings` writes and open the `path:line` it gives.
2. **Edit only the text,** between the quotes. Keep each `{name}` as it is, write a double quote inside the text as `\"`, and keep the text on one line.
3. **Check it.** Run `make strings-check`, which names any rule the edit breaks, such as a forbidden word or a placeholder that was lost. `cargo build` catches a placeholder that names no argument.
4. **See it.** `make tui-demo` opens vtium-config's screens on the screen goldens' fixtures in the terminal you work in. For the console's words, build a package or run the console on a VT as the VT review pages say.
5. **Write the snapshots again.** `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config-tab-<tab>` writes a tab's text snapshots again, and `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config --test screens` writes vtium-config's provisional screen goldens. A key table's text needs `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config-widgets --test contract`, and a key's description `VTIUM_BLESS=1 cargo test -p vtium generated_files` and `make man`. The written files go in a commit of their own after the words' commit, and the diff shows each screen the edit moved. A golden that the maintainer has already accepted changes only in such a commit, as tools/AGENTS.md says. Once ADR-1402's markers exist, an edit of a translated message's English also writes its template again, as ADR-1402 D12 says.
6. **Commit and hand it over.** Commit the words and the snapshots on your branch. The steering session merges the branch and runs the gates that it reaches.

### D8: the order, in slices

The move starts after the cards that are changing vtium-config's crates have landed, because it touches most files of each crate it moves. Each slice changes no text, so no snapshot and no golden moves: a moved snapshot means a word changed, and the card finds out why. The slices are:

1. **The pilot: the Settings tab.** The tool and its check land, with the Settings tab as the only crate in `crates.tsv`. The tab is the smallest that proves every rule. Its two literals in keys.rs move into its words.rs. Its two functions with a positional `{}`, `matching_count` and `about_key`, get named arguments. `settings_count` proves that each form of a count is written in full, and `NO_CHANGE` proves that one paragraph stays one text that the right pane wraps at 80×25. Each of D5's checks fails on a planted defect of its own kind and passes once the defect is gone. The slice writes the contributor page of D7 and `tools/strings/forbidden.tsv`, adds `make strings-check` to the gate line, and rewords CONTRIBUTING.md's rule "Shown words live in a catalog" to name words.rs.
   > Edited 2026-11-28: the maintainer dropped the report (D4). The slice's second sentence read "The tool, its report and its check land".
2. **The rest of vtium-config, one card for each crate,** in alpha.13: the Effects, Looks, Fonts, Flow and Help tabs, vtium-config-widgets, vtium-config-tui, vtium-config-core, vtium-config-macro and vtium-config. vtium-config-tui's 12 inline words modules and vtium-config-core's 7 become files, and the Help tab's words move from its topics.rs to its words.rs. A crate with more than about a thousand strings to move, as vtium-config-core has, is two cards. Each card proves that its crate passes the check with the crate listed, and that no snapshot or golden moves.
3. **check-config's messages,** in alpha.14: the words that `vtium check-config` prints and the Problems list shows, in crates/vtium/src/check and the configuration reader, the frit reader and the memory budget, and vtium-settings' messages.rs and outcome.rs. messages.rs's `Display` implementations stay beside their types, and each arm calls a words function that writes into the formatter. Each card proves that check-config prints the same bytes on its tests' configurations, and that the minspec binary stays within D6's allowance.
4. **The console's own words,** in alpha.14: notice.rs, the on-screen display, the panic screen, the login and boot lines, `vtium --help`, and the console's warn and error lines, one card for each part. Then the helper programs, vtium-clipboard, and each library crate whose error texts reach a person. Each card proves that the console's notices and screens draw as before, and that the minspec binary stays within D6's allowance.

### D9: what this record changes in ADR-1402

ADR-1402 stays the record of how vtium translates its text. This record changes only where a marked message is written.

- **D2's last bullet, "No catalog modules",** becomes: a message lives in its crate's words.rs, beside the code that shows it, and the marker `tr!` wraps its English there, as `pub fn no_more_consoles(head: &str, n: usize) -> String { tr!("No more consoles: {head} has its limit of {n}.", head = head, n = n) }`. The code that decides to show the message calls the function. gettext's template tool reads a marker in any file, so a translation finds each message by its English text as before. D2's other bullets, the marker, its bare name, its whole messages, and English to the log, stand.
- **D12's second slice** marks each message in the words.rs it has moved to by then, and its rules for AGENTS.md's "Strings on screen" say that a string on screen is written in English inside `tr!` in its crate's words.rs.
- **D12's fourth slice,** "The catalogs taken apart", is dropped. notice.rs's and messages.rs's words move into words.rs files instead, in this record's third and fourth slices.
- **D12's sixth slice** marks vtium-config's words in its words.rs files, and ADR-1201 D3's bullet "Its words live in a catalog module of the crate's own" stays true.

When this record is accepted, ADR-1402 gains a note at D2 and at D12 that says what this record changes there.

## Consequences

### Positive

- The maintainer finds every string by one file name, reads what each is for in its comment, and edits only its text.
- A person reads and edits a screen's words in one file, the words.rs beside its code, and a search for `words::NAME` finds each use.
  > Edited 2026-11-28: the maintainer dropped the report (D4). The line read "The report lists every string with its uses, so a person can read all of a screen's words in one pass and jump to each."
- The check stops a new string from landing outside a words.rs, so the convention holds once a crate has moved.
- A rewording moves only snapshots and goldens, which show the change as a person sees it, and no test that repeats the old text fails.
- The forbidden words of the words rule are checked on every change, so a literary word or a project term cannot return.
- The compiler checks each named argument, so a placeholder lost in an edit fails the build.
- A translation, when it comes, starts from files that hold only words, each whole and each with a comment a translator can read.

### Negative

- A reader of a screen's code follows `words::NAME` to read its text, which ADR-1402's rule avoided.
- The move touches most files of each crate it covers, so a branch that is open across a crate's card meets conflicts it resolves by hand, as with ADR-1513's splits.
- The check's rule for what reads as words is a heuristic, so a literal that reads as words but is not shown needs a marker comment.
- A one-word label that stays in the code that draws it is not in a words.rs, so a person rewords it in that code.
  > Edited 2026-11-28: the maintainer let one-word labels stay with their framework (`considered`). The first line said "A shown label of one lowercase word passes it", and the second line is new.
- The tool's lexer and its path resolver are code vtium maintains, about a thousand lines with their tests by this record's estimate.
- A text with a double quote reads `\"` in Rust source, which a person editing words has to keep.

### Neutral

- The key tables keep their text where it is, so a person rewords a key's help in a table, not in a words.rs.
  > Edited 2026-11-28: the maintainer dropped the report (D4). The line ended "and the report shows both".
- Each card that moves a crate's words also updates the claims and README rows that name the files it empties, as ADR-1513's split cards do.
- The words of decision records, docs pages and man pages follow docs/AGENTS.md, as before.
- On acceptance, ADR-1402 gains its notes at D2 and D12 (D9).

## Alternatives Considered

- **One generated catalog file,** the first reading of the maintainer's request: an entry for each string with what it is for, where it is used and the text, from which a build step writes the code's constants and functions. Not taken: the maintainer said editing each crate directly is enough (`basis`). A catalog needs a format of its own, since a parser for TOML or another format would be a new dependency, and a generator in a build script or a tool. Its "where used" column changes whenever code moves, so every branch that moves code conflicts on the catalog, and several cards work at once. The catalog also has to check each argument against its use, which the compiler does for a words function. The text would sit a step further from the code than a words.rs does.
- **The words where the code uses them,** ADR-1402 D2's rule. Not taken: no file lists them, so the maintainer would search the code for literals, which is what the maintainer asked to stop. A check could still list them, but a person rewording a screen would read through the screen's code to find its words.
- **One words module for each crate, split into a `words/` folder as it grows.** Not taken: the files in that folder carry other names, so a search for words.rs misses them. The maintainer chose a words.rs in each folder (`considered`).
- **A report of every string, `make strings`,** written for reading, with each string's comment, its text and each place it is used. Not taken: the maintainer wants the words to round-trip back into the code, and a report cannot be edited back (`considered`). D4 leaves room for a tool that exports the words and imports them again.
- **rustdoc's JSON for the tool.** Not taken: it needs a nightly toolchain, and it says nothing about where an item is used (`basis`).
- **syn in the tool.** Not taken: it parses more fully than a lexer, but the tool needs only tokens, and the tool then has no dependency at all.
- **The compiler's lints for unused items and missing docs.** `dead_code` warns only of an item the crate does not export, and many words items are public because a test or another crate names them. clippy's `missing_docs_in_private_items` would cover doc comments, but the tool checks them alongside its other rules with one message format, so a person meets one tool.
