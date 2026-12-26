# Guides for contributors

These guides take a change to vtium from an idea to a pull request. Each covers one task, takes a few minutes to follow, and ends with a link to the next. Every step uses ordinary tools: a shell, `rg` (ripgrep), an editor, cargo, make, git and a browser.

| Guide | What you do |
|---|---|
| [Build and run vtium locally](build-and-run.md) | Build the workspace, run the console on a VT or in tier 3's virtual machine, and install a branch on a test machine. |
| [Find a string vtium shows](find-a-string.md) | Go from words on a screen to the `words.rs` file and the item that hold them. |
| [Edit the words vtium shows](strings.md) | Change the text of an item, and learn the rules that `make strings-check` holds it to. |
| [Check a change before it lands](check-a-change.md) | Run the checks a change reaches, write the files that pin text again, and open a pull request. |

A rewording takes them in this order: find the string, edit it, run the console and look at the screen, then check the change and open the pull request.

vtium-config, the configuration editor, has a repository and [guides for contributors](https://github.com/vtium/vtium-config/blob/main/docs/contributing/index.md) of its own.

[CONTRIBUTING.md](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md) says what every contribution must show. [How vtium is judged](../concepts/how-vtium-is-judged.md) explains the tiers of tests, and [Finding code nothing uses](unused.md) describes the check `make unused`.
