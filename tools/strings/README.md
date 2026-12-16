# tools/strings

The words that vtium-config shows a person live in files named `words.rs`, beside the code that shows them. Each text is a named constant, or a small function whose arguments are named inside its text as `{name}`. `crates.tsv` lists the crates whose words have moved into words.rs files. This crate, `vtium-strings`, reads the source of those crates with a lexer of its own and builds none of them.

It does two jobs:

- `make strings-check` runs the words check, a gate of the gate line. It fails on a string of more than one word outside a words.rs, and on a words item that nothing uses or that has no doc comment. A text fails when it holds an unnamed placeholder, a line break, or a word that `forbidden.tsv` forbids, and a test fails when it repeats a text. In the crates and tables that `reworded.tsv` lists, a text also fails on a sentence of more than 25 words, a sentence that opens with "It", or with "This" or "That" before a verb, and a word that `dictionary.tsv` lists as one not to use. Each failure names its file and line.
- `make strings-review` writes a page that lists every words item, to `target/strings-review/index.html`, or into the folder that `OUT=DIR` names. Open the page in a browser to find a text. Each item shows its text, its doc comment and its file and line, which you copy into your editor or open from the page. Each item also shows the code that shows it, and a line of a snapshot where the text appears. A search box and a crate filter narrow the list. The page is read-only, and you change a text by editing its words.rs. The page is made from the code as it is, so make it again after a change.

The guides in [docs/contributing/](../../docs/contributing/) describe how to find, edit, build and check a text. ADR-1514 decides where the words live and what the check holds them to, and ADR-1520 decides how a sentence reads and which of its rules the check holds.
