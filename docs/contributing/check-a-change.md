# Check a change before it lands

Each change reaches some of vtium's checks and not others. Run the checks your change reaches while you work, write again on purpose the files that pin the text you changed, and then open a pull request.

## While you work

Run the formatter, clippy and the tests of each crate you changed. For a change to the Flow tab's words:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-features --all-targets -- -D warnings
make strings-check
cargo test -p vtium-config-tab-flow
```

A change to one crate can also move the tests of the crates that use it. The screens that vtium-config draws from every tab are one example. This command lists the crate and every crate that depends on it, ready for `cargo test`:

```sh
cargo tree -q -i vtium-config-tab-flow -e normal,dev --prefix none | sed 's/ .*//' | sort -u | sed 's/^/-p /'
```

For the Flow tab, it prints `-p vtium-config -p vtium-config-tab-flow -p vtium-tui-review`. Run those crates' tests with `--no-fail-fast`, so that cargo runs every test program even after one fails, and one run shows every test the change moved:

```sh
cargo test --no-fail-fast -p vtium-config -p vtium-config-tab-flow -p vtium-tui-review
```

AGENTS.md's [When the gate line runs](https://github.com/vtium/vtium/blob/main/AGENTS.md#when-the-gate-line-runs) says which checks each kind of file reaches. A page under `docs/` reaches `docs/scripts/prose --check` and the other docs checks, and `make docs` builds the site. The [gate line](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-gates) is every check, and CI runs all of it on each pull request. `make gates` runs it here, but it takes a long time, and a rewording seldom needs it.

## Write the pinned text again, on purpose

A test that pins text fails after a rewording, names the file that no longer matches, and says how to write that file again:

```text
example-paths-roaming-100x30 differs from crates/vtium-config-tab-flow/tests/snapshots/example-paths-roaming-100x30.txt; rerun with VTIUM_CONFIG_BLESS=1 to write it again
```

Run the failing test again with the variable it names. Then read every changed file with `git diff`. Each file shows a screen as a person sees it, so the diff should show your new words, rewrapped where they need more room, and nothing else. A change you did not expect means the edit did more than you meant, so find out why before you go on.

| What you changed | What writes the pinned files again |
|---|---|
| The words of a tab, under `crates/vtium-config-tab-<tab>/` | `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config-tab-<tab>` |
| Any words that vtium-config's TUI shows | `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config --test scenarios every_screen` writes the snapshots of every screen. `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config --test screens` writes the screen baselines. See [the scenarios' README](https://github.com/vtium/vtium/blob/main/crates/vtium-config/tests/scenarios/README.md) for details. |
| A key's label or meaning, in the key table `docs/architecture/platform/ADR-1403-keys.tsv` | `VTIUM_CONFIG_BLESS=1 cargo test -p vtium-config-widgets --test contract`, and then `--test keys_page`, which writes the page [vtium-config's keys](../reference/vtium-config-keys.md) |
| A configuration key's description, in `crates/vtium-settings/src/keys.rs` | `VTIUM_BLESS=1 cargo test -p vtium generated_files`, which writes [config.md](../config.md) and `vtium.conf.example`, and then `make man` |
| vtium-config's help on the command line, in `crates/vtium-config-core/src/help/words.rs` | `make man`, which writes `crates/vtium-config/man/vtium-config.1` |
| A screen that chapter 1 of the design notes shows | `make tui-macro MACRO=tools/tui-review/book/01-first-run.vtmacro CONSOLE=vtium`, and then copy each moved screen from `target/tui-macro/01-first-run/` into `docs/design-notes/vtium-config/01-first-run.md` by hand |

Some screen baselines are unapproved, because the maintainer has not approved their layout yet. Their test passes, and it prints `unapproved baseline NAME drifted` for each one your words moved. Write them again all the same, with the command in the table, so that they show the new words.

The test of the design notes, `cargo test -p vtium-tui-review --test book`, fails when a screen of chapter 1 moved, and prints the screen as the TUI now draws it. `make man-check` fails while a man page is out of date. Pages under `docs/` can quote a screen's words too, such as the guide [Configure vtium](../configure.md). Search them for the old words with `rg -F 'old words' docs README.md`, and change each page that quotes them.

## Commit the change

Make two commits on a branch of your own. The first holds the words. The second holds the files the commands above wrote, so its diff shows each screen your edit moved. A baseline that the maintainer has already approved changes only in a commit of that kind. See [The baselines](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-baselines) for details.

```sh
git switch -c words/flow-roaming main
git add crates/vtium-config-tab-flow/src/words.rs
git commit -m "fix(vtium-config-tab-flow): the roaming inputs say where they type"
git add crates/vtium-config-tab-flow/tests/snapshots crates/vtium-config/tests
git commit -m "test(vtium-config): the snapshots show the roaming inputs' new words"
```

Every commit to vtium is signed with an SSH key. The section [Licence](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#licence) of CONTRIBUTING.md says how to set signing up. `git config core.hooksPath tools/git-hooks` turns on the hook that refuses to push an unsigned commit.

## Before you push

`make ci-local` runs the workspace's tests in a container that matches the Ubuntu 24.04 runner CI uses. A test that passes on your machine and fails on CI then shows up before the push. It needs podman or docker, and it takes several minutes. `BUILDS=default` runs only the default build, which halves the time. `TEST_ARGS` takes the place of `--workspace` in both cargo commands, so `make ci-local TEST_ARGS='-p vtium-term'` runs only vtium-term's tests. `tools/ci-local/run --dry-run` with the same arguments prints the commands that each build would run, and runs nothing.

## Open the pull request

Push the branch, to your fork of vtium or to vtium's repository if you can push there. Then open a pull request against `main`, on GitHub's page for the branch or with `gh pr create --base main`. Its body lists each check you ran and its result, as [The pull request](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-pull-request) asks. GitHub runs the Docs workflow on the pull request. The maintainer runs the gate line on its commit with `make gates`, and `make gates-status` posts the pass as the commit status `gates (local)`. The change merges once that status and the Docs workflow's checks pass, and a reviewer accepts it.

Back to [the guides for contributors](index.md). See also [Edit the words vtium shows](strings.md).
