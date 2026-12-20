# Contributing to vtium

Contributions are welcome. You may write them by hand, work with AI coding agents, or both; vtium itself is built by one maintainer steering agents, and [How vtium is built](docs/concepts/how-vtium-is-built.md) explains how. Read [docs/architecture.md](docs/architecture.md) for the crates and what each one owns.

This page first says what judges a change, and then how to build one.

## What judges a change

### The tiers

vtium is judged in tiers: unit tests, tier 1's replays of byte streams compared as text, the capability probes, tier 2's pictures compared pixel for pixel, tier 3's screens captured from vtium running on a VT in a virtual machine, and last the maintainer's review by eye on a real VT. [How vtium is judged](docs/concepts/how-vtium-is-judged.md) explains each tier, and [tools/AGENTS.md](tools/AGENTS.md#how-vtium-is-judged) gives their commands.

### The baselines

A baseline is a saved expected result that a tier compares vtium's output with. Inside a change, its author never rewrites, widens or regenerates the baseline that judges it. A baseline moves only in a commit of its own, a baseline commit, which lists each value that moved and why. A contributor may propose such a commit, and never approves its own baseline. A new baseline is unapproved until it is approved: vtium compares it and reports a difference, and the difference fails no run. Baselines are approved in two tiers, which [ADR-1503 D10](docs/architecture/project/ADR-1503-vtium-judges-itself-by-its-own-goldens-and-its-committed-tree-names-no-c-fork.md) decides. The maintainer reviews each image baseline, from tier 2, tier 3 or the specimens, by eye before it lands. A state baseline of tier 1 belongs to a readable case that cites the specification statement it tests in a `# spec:` line. You write the case's expected result from the specification, or take it from an outside reference, before you run vtium on the case. When that expectation agrees with vtium's output, a reviewer who did not write the case checks the citation. The baseline is then approved without the maintainer's review of each case. When a comparison fails, a reviewer who did not write the change settles it if the specification or a recorded decision leaves one reading. The maintainer decides the rest.

Behaviour follows the protocol specifications. Where a specification leaves room, vtium's baselines decide.

### ADR-1000's rows

ADR-1000's tables list every mode and feature vtium supports, ignores or refuses. A test that drives a row's behaviour through the crate that implements it, and checks the result, names the row in a `// covers: <id>` comment above it, or a `# covers: <id>` comment in a replay file. A test of a lower layer the row depends on carries no tag. `docs/scripts/coverage` checks the tags and states how ids are formed, and `docs/scripts/coverage --update` writes the tables' `tests` column from them.

## A contribution brings its judge before its code

A contribution starts with what will judge it: a test, a new baseline marked unapproved, or the ADR-1000 row it serves. A fix starts with a test that the defect makes fail. A capability starts with the harness case that would catch its absence, in the same pull request, and a capability without one is not accepted. A contribution that changes what vtium draws or answers brings the baseline commit that records it, as a commit of its own.

Each new test or check is seen to fail before it is trusted: it fails without the change, or with the defect it catches planted on a copy of the file, and it passes with the change.

## Building a change

### The gates

The gates are the checks every change passes before review. [AGENTS.md](AGENTS.md#the-gates) lists them in order as one command line, and `make gates` runs the same commands and reports each one's result. The maintainer runs them on a pull request's commit, and `make gates-status` posts the pass on GitHub as the commit status `gates (local)`. GitHub's CI runs the same checks once a day on main. A gate that cannot run where you work, such as one that needs the network, is reported as not run, with the reason.

`rust-toolchain.toml` pins the Rust toolchain that the gates and CI run on, and rustup installs it the first time you run cargo in the checkout. `rust-version` in `Cargo.toml` is the oldest Rust that vtium builds on, and `make msrv`, one of the gates, builds the workspace, its tests included, and the minspec profile with it. To move the pin, change `channel` in `rust-toolchain.toml`, fix what the gates then report, and put both in one commit.

The keyboard tests read real keyboard layouts that `crates/vtium-platform/tests/keymaps/` holds as committed files, so `cargo test` needs nothing more. To compile those files again, `make keymaps` needs `xkbcli`, libxkbcommon's command line tool, and xkeyboard-config with its pkg-config file. The package libxkbcommon provides `xkbcli` on Arch, libxkbcommon-tools on Debian and libxkbcommon-utils on Fedora. The fixtures' README says when to run it.

[AGENTS.md](AGENTS.md) also describes the rest of the working loop, from the worktrees to `integration`. [tools/AGENTS.md](tools/AGENTS.md#the-vt-review) describes the VT review, and [the steering page](docs/contributing/steering.md) says how work reaches main.

### Commands you'll use

Run `make` at the top of the checkout for a short list of common tasks. To explore a group of commands, try `make help TOPIC=tui` or `make help TOPIC=tier3`.

| Command | What it does |
|---|---|
| `cargo build --workspace` | Builds every crate and tool in the workspace, in the debug profile. |
| `make minspec` | Builds the smallest vtium binary against a pinned glibc 2.36 sysroot, which it fetches first. It needs clang. |
| `cargo test -p <crate> --all-features` | Runs one crate's tests with every feature on, as in `cargo test -p vtium-term --all-features`. |
| `cargo clippy --workspace --all-features --all-targets -- -D warnings` | Runs clippy the way the gates run it, so every warning is an error. |
| `make gates` | Runs every gate and reports each one's result. `make gates JOBS=N` runs up to N gates at once. By default it uses half the CPU cores or 8 jobs, whichever is greater. |
| `make conformance` | Runs tier 1: it replays the byte streams in `tools/conformance/corpus/` and compares the screens and replies with their baselines. |
| `make tier2` | Runs tier 2: it draws its screens in memory and compares them with their baselines pixel for pixel. |
| `make tier3-minimal`, `make tier3` | Run tier 3 in a QEMU/KVM virtual machine: the minspec variants on 1 vCPU and 512 MB, or the five default variants. `VARIANTS="..."` names others. [tools/tier3/README.md](tools/tier3/README.md) lists what tier 3 needs. |
| `make test-tools` | Tests the project's own tools, such as the VT review tools, the tier 3 harness, the gate runner and the docs checks. |
| `make vt-check GUIDE=<name>`, `make vt-accept` | Run a guided check or the acceptance pass on a real VT, with sudo. See [The VT review](docs/vt-review.md#running-it) for details. |
| `make man` | Writes vtium's man pages in `man/` again from their sources. |
| `make specimens` | Draws the sample renderings in `docs/specimens/` again. |
| `make fuzz FUZZ_TARGETS=<crate>:<target>` | Runs a fuzz target for 60 s and records the run in the crate's `fuzz/runs.tsv`. It needs a nightly toolchain and cargo-fuzz. |
| `make help` | Lists all documented targets and their options. |

### The pull request

- One change per pull request.
- The pull request carries the proofs: each gate's command and result, and the runs that show each new test or check failing and then passing.
- It states how its code was written: with AI agents, naming the model and tool if you know them; by hand; or mixed, saying which parts. The maintainer's own code is written by agents under review, and says so the same way. Nothing is rejected for how it was written: every change runs the same gates and gets the same review.

### The submitter answers for it

Before you open the pull request, you have run the gates and read the whole diff yourself.

The person who submits a pull request can explain its purpose, what caused the need for it (the defect or the capability gap), its effects (what it changes and what could break), and its value. Review will challenge its design, its trade-offs and its proofs, and the submitter is expected to defend them in their own words.

However impressive a change is, it is not merged without a defence: why it is needed, and what happens when it is merged. Effects the submitter has not examined, or that the proofs show to be harmful, block it. A change its submitter cannot explain or defend is closed, whoever or whatever wrote the code.

## Issues

Bug reports and capability requests have their own forms. A capability request is a work item:

- **Goal:** one sentence on what a user sees or can do once it lands.
- **Spec:** the document the behaviour follows, such as xterm ctlseqs, the kitty protocol docs or ECMA-48, with a link.
- **Crates:** the crates it touches.
- **Acceptance:** the harness case that will prove it works.

A change that needs a design decision first gets the `design` label. The decision is recorded before the code is written.

Decisions are recorded as ADRs in `docs/architecture/`, created and checked with `docs/scripts/adr`. The docs conventions are in [docs/architecture.md](docs/architecture.md#tables-references-and-maps).

## Rules for the code

- **`unsafe` only in `vtium-platform` and `vtium-image-helper`.** `vtium-platform` holds it for ioctls and FFI, and `vtium-image-helper` in its one module `src/fork.rs`, which forks the helper's worker (ADR-1101 D1). Each site allows it with an `#[expect(unsafe_code, reason = "...")]` and carries a SAFETY comment. `vtium-platform` and `vtium-image-helper` carry `#![deny(unsafe_code)]`, and every other crate's library carries `#![forbid(unsafe_code)]`. The console binary's `main.rs` carries `#![forbid(unsafe_code)]` too, so its broker, the root process of the privilege split (ADR-1400 D4), makes the calls that need `unsafe` through `vtium-platform`. The other `main.rs` files set no level for `unsafe_code` and use none. [Architecture](docs/architecture.md) lists the sites.
- **Shown words live in a words.rs.** Every string of more than one word that vtium shows a person is written in a file named `words.rs`, beside the code that shows it, and nowhere else. That holds on its screens and on the command line. A crate's `src/words.rs` holds the words of the files at its root, and a module folder with screens of its own has a `words.rs` of its own. Each string is a constant, or a small function whose values are named inside its text, as `{n}`. Each has a doc comment that says what it is for and where it shows. Code names it as `words::NAME`, and a test compares against that item instead of repeating its text. Each entry is a whole message: a choice between wordings is two entries, never a sentence built from pieces. Anything that is not words to translate enters a message as a placeholder's value: a name, a path, a number, a key's name, the file's own syntax, or the system's error text. A message about a problem says what happened, then what the person can do next. Tier 2 and the specimens draw the console's words from the same functions the console calls. Log lines at info, debug and trace level stay where they are. A one-word label may stay in the code that draws it. The crates move one at a time, and `make strings-check` holds each crate that `tools/strings/crates.tsv` lists to these rules. [docs/contributing/strings.md](docs/contributing/strings.md) gives the rules and the loop for editing the words. [The guides for contributors](docs/contributing/index.md) show how to build and run a local copy, find a string and check a change. Until their move, the console's notices stay in `crates/vtium/src/notice.rs` and the head file's messages in `crates/vtium-settings/src/messages.rs`. The known exceptions, still to move: the configuration reader's, the frit reader's and the memory budget's lines that check-config prints (`crates/vtium/src/config/`, `font.rs`, `config/budget.rs`), the head file outcome's lines in `crates/vtium-settings/src/outcome.rs`, and the usage lines of `vtium --help` in `main.rs`.
- **Bounded parsing.** Anything read from the pty comes from an untrusted program. Every buffer, string, parameter list and image that input can grow has a fixed limit.
- **Write from specs and permissive sources, never from kitty's code.** Implement from published protocol specifications and from permissively licensed implementations such as Ghostty, WezTerm, foot and libsixel. kitty is GPL-3.0, and its source is not read while working on vtium, by a person or by an agent. kitty as a running program may be used for black-box comparison. The rule keeps vtium's code under the MIT licence. A file adapted from a permissive source names the source and its licence in its header.

## Licence

Contributions are made under the MIT licence in [LICENSE](LICENSE). A file ported from kmscon or libtsm keeps the copyright notice it carried, beside vtium's; [COPYING](COPYING) describes the notices.

Every commit to vtium is signed with an SSH key, from 2026-11-10 on. Set `gpg.format = ssh`, `user.signingkey` and `commit.gpgsign = true` in your git config, and add the key to GitHub as a signing key. The pre-push hook in `tools/git-hooks/` refuses a push that carries an unsigned commit made after that date. Turn it on with `git config core.hooksPath tools/git-hooks`.

## Conduct

Participation is covered by the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

Report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes, not in a public issue.
