# unapproved

Each store of vtium's baselines keeps a file named `unapproved.tsv` that lists the baselines the maintainer has not approved yet. A listed baseline is compared and reported, and fails no run, while a difference from any other baseline fails. ADR-1503 D10 and D11 decide this. This crate is the one Rust reader and writer of those files. The tools read it as a dependency, and the tests of vtium-config's crates and of vtium-render as a dev-dependency, so it depends on nothing and builds no part of vtium.

Every list has one format. A line that starts with `#` is a comment, and a blank line is skipped. Every other line is a row: the baseline's key, a tab, and the reason it waits for review. `List::parse` refuses a row with no tab, a second tab, no key or no reason, and a key listed twice, and the message names the file and the line. Each store checks on its own that every key names one of its baselines, because only the store knows its baselines.

A tool that writes a new baseline adds its row with `List::add`, and the picture sheet takes an approved row off with `List::remove`. Both keep every other line of the file as it was, so the comments and the order of the rows stay.

Tier 3's Python harness reads the same format through `tools/tier3/t3_unapproved.py`.
