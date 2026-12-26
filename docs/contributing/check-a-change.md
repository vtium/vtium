# Check a change before it lands

Each change reaches some of vtium's checks and not others. Run the checks your change reaches while you work, write again on purpose the files that pin the text you changed, and then open a pull request.

## While you work

Run the formatter, clippy and the tests of each crate you changed. For a change to the words of vtium-devices, the crate that names displays and input devices:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-features --all-targets -- -D warnings
make strings-check
cargo test -p vtium-devices
```

A change to one crate can also move the tests of the crates that use it. This command lists the crate and every crate that depends on it, ready for `cargo test`:

```sh
cargo tree -q -i vtium-devices -e normal,dev --prefix none | sed 's/ .*//' | sort -u | sed 's/^/-p /'
```

For vtium-devices, it prints eight packages, the console `vtium` and tier 2's `vtium-tier2` among them. Run those packages' tests with `--no-fail-fast`, so that cargo runs every test program even after one fails, and one run shows every test the change moved. For example, for the crate and the console:

```sh
cargo test --no-fail-fast -p vtium-devices -p vtium
```

AGENTS.md's [When the gate line runs](https://github.com/vtium/vtium/blob/main/AGENTS.md#when-the-gate-line-runs) says which checks each kind of file reaches. A page under `docs/` reaches `docs/scripts/prose --check` and the other docs checks, and `make docs` builds the site. The [gate line](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-gates) is every check, and `make gates` runs all of it. It takes a long time, and a rewording seldom needs it. GitHub's CI runs the same checks once a day on main.

## Write the pinned files again, on purpose

Some committed files hold what vtium shows, and a test fails when they no longer match. Write such a file again with the command in the table, and then read every changed file with `git diff`. A change you did not expect means the edit did more than you meant, so find out why before you go on.

| What you changed | What writes the pinned files again |
|---|---|
| A configuration key's description, in `crates/vtium-settings/src/keys.rs` | `VTIUM_BLESS=1 cargo test -p vtium generated_files`, which writes [config.md](../config.md) and `vtium.conf.example`, and then `make man` |
| The commands or options of `vtium`, or a template in `tools/man/templates/` | `make man`, which writes the pages in `man/`. `make man-check` fails while one is out of date. |
| Words that the console draws, such as a notice | `make tier2` fails on each approved picture that moved, and names the unapproved ones that moved too. No tool writes these baselines: copy each moved picture from `tools/tier2/out/actual/` to `tools/tier2/baselines/`, and add a row for each approved one to `tools/tier2/unapproved.tsv`. |
| What a terminal answers or how its screen reads, in tier 1 | `make conformance` names each case that moved. Remove the moved baselines by hand, and then run `make bless`, which writes each missing one again and lists it as unapproved. |

A baseline is unapproved until the maintainer approves it, and an unapproved baseline that differs fails no run. Write it again all the same, so that it shows the new words.

Pages under `docs/` quote the console's words too, such as [Troubleshooting](../troubleshooting.md). Search them for the old words with `rg -F 'old words' docs README.md`, and change each page that quotes them.

A change to a crate that vtium-config uses, such as `vtium-settings` or `vtium-font`, can move that program's screens as well. Its repository builds with one pinned commit of vtium, so nothing there changes until the pin moves. [Its guide](https://github.com/vtium/vtium-config/blob/main/docs/contributing/check-a-change.md) says how to check the change there.

## Commit the change

Make two commits on a branch of your own. The first holds the words. The second holds the baselines that moved, so its diff shows each one. A baseline that the maintainer has already approved changes only in a commit of that kind. See [The baselines](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-baselines) for details.

```sh
git switch -c words/no-keyboard main
git add crates/vtium/src/notice/words.rs docs/troubleshooting.md
git commit -m "fix(notice): the notice for a missing keyboard says what to connect"
git add tools/tier2/baselines tools/tier2/unapproved.tsv
git commit -m "test(tier2): the baselines show the notice's new words"
```

Every commit to vtium is signed with an SSH key. The section [Licence](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#licence) of CONTRIBUTING.md says how to set signing up. `git config core.hooksPath tools/git-hooks` turns on the hook that refuses to push an unsigned commit.

## Before you push

`make ci-local` runs the workspace's tests in a container that matches the Ubuntu 24.04 runner CI uses. A test that passes on your machine and fails on CI then shows up before the push. It needs podman or docker, and it takes several minutes. `BUILDS=default` runs only the default build, which halves the time. `TEST_ARGS` takes the place of `--workspace` in both cargo commands, so `make ci-local TEST_ARGS='-p vtium-term'` runs only vtium-term's tests. `tools/ci-local/run --dry-run` with the same arguments prints the commands that each build would run, and runs nothing.

## Open the pull request

Push the branch, to your fork of vtium or to vtium's repository if you can push there. Then open a pull request against `main`, on GitHub's page for the branch or with `gh pr create --base main`. Its body lists each check you ran and its result, as [The pull request](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#the-pull-request) asks. GitHub runs the Docs workflow on the pull request. The maintainer runs the gate line on its commit with `make gates`, and `make gates-status` posts the pass as the commit status `gates (local)`. The change merges once that status and the Docs workflow's checks pass, and a reviewer accepts it.

Back to [the guides for contributors](index.md). See also [Edit the words vtium shows](strings.md).
