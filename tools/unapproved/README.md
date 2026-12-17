# unapproved

Each store of vtium's baselines keeps a file named `unapproved.tsv` that lists the baselines the maintainer has not approved yet. A listed baseline is compared and reported, and fails no run, while a difference from any other baseline fails. ADR-1503 D10 and D11 decide this. This crate is the one Rust reader and writer of those files. The tools read it as a dependency, and the tests of vtium-config's crates and of vtium-render as a dev-dependency, so it depends on nothing and builds no part of vtium.

Every list has one format. A line that starts with `#` is a comment, and a blank line is skipped. Every other line is a row: the baseline's key, a tab, and the reason it waits for review. `List::parse` refuses a row with no tab, a second tab, no key or no reason, and a key listed twice, and the message names the file and the line. Each store checks on its own that every key names one of its baselines, because only the store knows its baselines.

A tool that writes a new baseline adds its row with `List::add`, and the picture sheet takes an approved row off with `List::remove`. Both keep every other line of the file as it was, so the comments and the order of the rows stay.

Tier 3's Python harness reads the same format through `tools/tier3/t3_unapproved.py`.

## make bless

The crate's program `bless`, which `make bless` runs, writes every store's baselines again from vtium's output in one pass. `src/bin/bless/stores.rs` lists each store: its unapproved list, where its baselines are, and the step that writes them. Most steps are vtium-config's tests with `VTIUM_CONFIG_BLESS=1`, which run together under cargo-nextest, so each test binary builds once. Tier 1's two stores run the make targets that write a missing baseline and list it. Stores of different builds run side by side, and each build writes its output to a log in `target/bless/`.

`bless` takes the state of the working tree before and after the steps, and each file whose state differs moved. A crate's snapshot tests list nothing, so `bless` lists each snapshot that moved in its store's list, as unapproved since that day. It never takes a row off a list. Then it prints, store by store, the files that moved and the rows each list gained, or `nothing moved`, and the files outside any store that the run wrote.

`STORES='tab-flow screens'` runs only the stores it names. With no `STORES`, `make bless` leaves out the specimens and tier 2's test cases, which fetch pinned fonts the first time, and says how to run them. It also names the stores that no tool writes: vtium-render's pictures, tier 2's screens and tier 3. `REASON=TEXT` gives the reason of each row that `bless` adds. A test holds the table to the lists that `git ls-files` finds, so a new store needs a row there.
