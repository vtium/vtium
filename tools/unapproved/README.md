# unapproved

Each store of vtium's baselines keeps a file named `unapproved.tsv` that lists the baselines the maintainer has not approved yet. A listed baseline is compared and reported, and fails no run, while a difference from any other baseline fails. ADR-1503 D10 and D11 decide this. This crate is the one Rust reader and writer of those files. The tools read it as a dependency, and the tests of the crates that keep baselines as a dev-dependency, so it depends on nothing and builds no part of vtium.

Every list has one format. A line that starts with `#` is a comment, and a blank line is skipped. Every other line is a row: the baseline's key, a tab, and the reason it waits for review. `List::parse` refuses a row with no tab, a second tab, no key or no reason, and a key listed twice, and the message names the file and the line. Each store checks on its own that every key names one of its baselines, because only the store knows its baselines.

A tool that writes a new baseline adds its row with `List::add`, and the picture sheet takes an approved row off with `List::remove`. Both keep every other line of the file as it was, so the comments and the order of the rows stay.

Tier 3's Python harness reads the same format through `tools/tier3/t3_unapproved.py`.

## The declared stores

A file named `baseline-stores.conf` declares stores: a section for each, with its unapproved list, the patterns of its baselines' paths, how a row names a baseline, and the step that writes the baselines again. The module comment of `src/stores.rs` lists the keys. `make picture-sheet` and `make bless` find every file of that name in the tree and name no store in their code, so a repository with stores of its own needs only its declaration to use both. vtium-config's repository uses both this way. `bless` works on the git checkout it runs in, and the program `picture-sheet` on the one that `--root` names, the current folder by default.

Each owner declares its own stores. `tools/baseline-stores.conf` holds those of vtium's tools and crates, and `crates/vtium-config/baseline-stores.conf` those of vtium-config, which leave with vtium-config's folders.

A store that vanishes by mistake is an error, because a store is on record twice, in its section and by its `unapproved.tsv`, and the tools hold each record to the other. Both refuse to run, and this crate's test `checkout` fails, in three cases: a declared store has lost its list or all its baselines, a list has no declared store, or a picture or text in a folder named `baselines` or `snapshots` belongs to no store. To remove a store on purpose, delete its folder and its section, or its owner's folders with the declaration inside. The picture sheet then names each store that its first commit declares and its second does not, with how many baselines went, so the maintainer sees the removal. One baseline that vanishes from a store that stays fails the store's own tests, as before.

## make bless

The crate's program `bless`, which `make bless` runs, writes every store's baselines again from vtium's output in one pass. Most steps are tests that write their baselines with `VTIUM_CONFIG_BLESS=1`, which run together under cargo-nextest, so each test binary builds once. Tier 1's two stores run the make targets that write a missing baseline and list it. Stores of different builds run side by side, and each build writes its output to a log in `target/bless/`.

`bless` takes the state of the working tree before and after the steps, and each file whose state differs moved. A crate's snapshot tests list nothing, so `bless` lists each snapshot that moved in its store's list, as unapproved since that day. It never takes a row off a list. Then it prints, store by store, the files that moved and the rows each list gained, or `nothing moved`, and the files outside any store that the run wrote.

`STORES='tab-flow screens'` runs only the stores it names. With no `STORES`, `make bless` leaves out the specimens and tier 2's test cases, which fetch pinned fonts the first time, and says how to run them. It also names the stores that no tool writes: vtium-render's pictures, tier 2's screens and tier 3. `REASON=TEXT` gives the reason of each row that `bless` adds.
