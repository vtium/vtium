---
contract: adr/v1
kind: decision
verb: change
capability: platform
amends:
  - 'ADR-1201#D2: one tool, and its commands'
  - 'ADR-1514#D3: which strings are in'
basis:
  - operator: aaronsb
    level: guided
    said: "every command gets a help, so if I type vtium-config library help or vtium-config library list help, or vtium-config library take look help those would all print consistent help cards. we should take advantage of our own formatting (colors, underlines, wavy, bold, double size, etc) when we detect vtium terminal. (essentially, we should support vtxx modes by probing the terminal)"
    via: "the maintainer in the steering session on 2026-12-08, about using vtium-config in a terminal; the GitHub issue that asks for help by command depth, styled help and shell completion records the request"
  - operator: aaronsb
    level: guided
    said: "vtium-config is long to type … run bare, it prints several pages of help. It should list only the top commands … a hierarchical command tree should give tab completion in shells such as zsh"
    via: "the maintainer in the steering session on 2026-12-08, as the steering session wrote it into the GitHub issue that asks for help by command depth"
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "by using the same command tree that the tui I think uses 'behind the scenes' this will make the cli and tui relatively consistent"
    via: "the maintainer in the steering session on 2026-12-08, relayed by the steering session as an addition to this record"
  - evidence: "Read by this record's agent on 2026-12-08 at integration 554742a26, with vtium-config built from that commit. The commands are one flat list, `Command` in crates/vtium-config-core/src/help/mod.rs: 29 top-level words, whose 56 usage forms (`Form`, `TOPICS`) are written as flat strings such as `library take look|head NAME`. `run` in crates/vtium-config/src/cli.rs dispatches the first word, and each command parses the words after it by hand, as `FlowCli`'s library arm in crates/vtium-config-core/src/flowcli/mod.rs matches `(\"take\", [kind @ (\"look\" | \"head\"), name])`. Bare `vtium-config` and `vtium-config --help` print the same usage (`usage` in help/mod.rs): 121 lines, 161 rows when wrapped at 80 columns, 37 lines wider than 80 columns, the widest 383. `--help TOPIC` prints one command's topic. `vtium-config help` and `vtium-config library help` fail as usage errors that say `Try vtium-config --help.`, and `-h` is an unknown option. The usage lists `library rm look|head|rule NAME` but not `library add rule N` or `library take rule N`, which the parser accepts, and `LIBRARY_DETAIL` says rules in the library and removing an item do not work yet, though the parser runs both. tools/man/src/config.rs builds vtium-config(1), 511 lines, from `help::SYNOPSIS`, `help::DESCRIPTION`, `help::topics()`, `help::EXIT_STATUS` and `options::VALUE_OPTIONS`, and the Help tab's Commands (crates/vtium-config-tab-help/src/topics.rs) read `help::topics()` too. No shell completion exists anywhere in the tree."
  - evidence: "Read at the same commit: what vtium-config knows of the terminal it runs in is found in five places. `is_vtium` and `ask` in crates/vtium-config-core/src/switch.rs send XTVERSION and DA1 to /dev/tty in raw mode (`Raw`, which holds SIGTERM, SIGHUP, SIGINT and SIGQUIT and drops unread input when it ends) and read until DA1's reply or `WAIT`, one second. The TUI's start batch (`start` in crates/vtium-config-tui/src/live/mod.rs, `Query` and `Askers` in crates/vtium-config-core/src/ui/shared.rs) asks XTVERSION, OSC 50's query, the kitty graphics query and XTWINOPS 14, ended by DA1, and `decide` calls the terminal a vtium console when XTVERSION's text starts with `vtium(`. `draws_pictures` in crates/vtium-config/src/preview.rs asks the kitty graphics query through `switch::ask`. `plan` in crates/vtium-config-core/src/banner.rs picks the banner's color depth from TERM and COLORTERM and refuses a non-empty NO_COLOR, TERM unset or `dumb`, `vtNNN`, `-m` and `-mono` names and a CJK locale. `enabled` in crates/vtium-config-widgets/src/color.rs turns the TUI's color off under a non-empty NO_COLOR and with TERM unset or `dumb`. The reply decoder (`Reply` in crates/vtium-config-widgets/src/input.rs) keeps DA1's reply as `Reply::Attributes` and drops its parameters. Nothing sends DA2, DECRQM or XTGETTCAP."
  - evidence: "Read in ADR-1000's features table and vtium's code at the same commit: vtium supports `query.da1`, `query.da2`, `query.decrqm`, `query.xtversion` and `query.xtgettcap`, and the SGR rows `sgr.bold`, `sgr.dim`, `sgr.italic`, `sgr.underline`, `sgr.underline-style` (SGR 4:0 to 4:5, curly is 4:3), `sgr.underline-color` (SGR 58 and 59), `sgr.extended-color` (256 colors and direct color), `sgr.strike` and `sgr.overline`, and `text.line-size` (DECDWL, DECDHL and DECSWL), all with status supported. vtium answers DA1 with `CSI ? 62 ; 22 c`, and 4 more when built with sixel (crates/vtium-term/src/terminal/reply.rs), and XTVERSION with `vtium(VERSION)` (`DEFAULT_VERSION`). Its XTGETTCAP table, generated from install/xterm-vtium.ti (crates/vtium/src/termcap/table.rs), answers `Smulx`, `Setulc`, `Su`, `Tc` and `colors`. vtium starts each session with TERM=xterm-vtium and COLORTERM=truecolor (crates/vtium/src/child.rs)."
  - evidence: "Read at the same commit: the TUI dispatches through ADR-1403's two tables, the interface tree (ADR-1403-tree.tsv, 75 nodes, one for each screen, layer and menu) and the key table (ADR-1403-keys.tsv, 333 rows, each one key's meaning in one state, with its `means` text and its `label`). The test `the_compiled_tables_match_the_tsvs` compiles both into crates/vtium-config-widgets/src/contract/text.rs (`Node`, `Row`). The navigation module turns a key or a menu item into an `Action` naming a row (crates/vtium-config-core/src/ui/action.rs), and a tab answers with `Command`s: effects, changes and requests (crates/vtium-config-core/src/ui/command.rs). An edit is a `document::Change`, which `ConfEdit::apply` in crates/vtium-config-core/src/document/conf.rs turns into a call of `ops::rule_add`, `ops::head_add`, `ops::look_add` and the rest. `FlowCli` calls the same `ops` functions directly. The File and Actions menus' items are named in crates/vtium-config-tui/src/menus/file.rs and menus/words.rs. No row of the key table, no node of the tree and no menu item names a command of the command line, and `help::Command` names no row."
  - evidence: "Checked by this record's agent on 2026-12-08: no package in Arch Linux's core and extra file lists (pacman -F) and none in Debian trixie (the contents search on packages.debian.org) installs a file named `vtc`, `vtcfg` or `vtconf` in a bin folder."
  - precedent: ADR-1201
  - precedent: ADR-1403
  - precedent: ADR-1206
  - precedent: ADR-1507
  - precedent: ADR-1514
  - precedent: ADR-1402
  - precedent: ADR-1513
  - precedent: ADR-1000
observable:
  - "`vtium-config` with no command prints the root card: the top commands in groups, each with its one-line summary, and two lines on how to get more; every line fits 80 columns"
  - "`vtium-config library help`, `vtium-config library list help`, `vtium-config library take look help`, `vtium-config help library take look`, `vtium-config library take look --help` and `vtium-config library take look -h` each print that command's card, with the same parts in the same order at every depth"
  - "`vtium-config --help library` still prints the library card, and `vtium-config --help about` still prints the banner"
  - "`vtium-config library take` with no kind prints a usage error that ends `Try vtium-config library take help.` and exits 2"
  - "`vtium-config library take look help | cat` holds no escape byte, and under `NO_COLOR=1` on a vtium console the card keeps bold, underline and the double-size title and sends no color"
  - "On a vtium console, the card's title is a double-size line and each placeholder such as NAME has a curly underline; with the escape sequences removed, its text is the plain card's"
  - "On a terminal that answers no query, `vtium-config help` prints the plain card within about one second, and the shell's next prompt shows no stray bytes"
  - "`vtium-config install help` and the TUI's F1 entry for [Ctrl+S] Save show the same one-line summary, and each names the other: the card says Save in the TUI does this, and F1 names `vtium-config install`"
  - "In zsh, bash and fish, Tab after `vtium-config ` lists the top commands, and Tab after `vtium-config look set ` lists the draft's looks"
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "every command gets a help, so if I type vtium-config library help or vtium-config library list help, or vtium-config library take look help those would all print consistent help cards. we should take advantage of our own formatting (colors, underlines, wavy, bold, double size, etc) when we detect vtium terminal. (essentially, we should support vtxx modes by probing the terminal)"
    via: the maintainer in the steering session on 2026-12-08, about using vtium-config in a terminal; the request that this record answers
  - operator: aaronsb
    said: "by using the same command tree that the tui I think uses 'behind the scenes' this will make the cli and tui relatively consistent"
    via: the maintainer in the steering session on 2026-12-08, relayed by the steering session as an addition to this record
  - operator: aaronsb
    said: "I accept all leans [the short name vtcfg; the levels bare, partial and native; completion for zsh, bash and fish; Save and install keep both names, each naming the other; the root card lists each command with its summary]"
    via: the maintainer in the steering session on 2026-12-08, after reading the steering session's decision page for alpha.15's three open calls, which showed the root card at 80 columns both ways
    covers: [the short name, the levels, the shells, one name or two, the root card]
status: accepted
date: 2026-12-08
deciders:
  - aaronsb
related:
  - ADR-1200
  - ADR-1405
---

# ADR-1407: vtium-config's commands form one tree that gives every command a help card, styles help by what the terminal answers, and completes in the shell

## Summary

- **Asked by the maintainer (2026-12-08):** every command and subcommand of vtium-config has a help card of its own, printed the same way at every depth, as in `vtium-config library help`, `vtium-config library list help` and `vtium-config library take look help`. Run bare, vtium-config lists only the top commands. On a vtium console, and on another terminal that supports them, help uses colors, underlines (curly included), bold and double-size lines, which vtium-config finds by probing the terminal. The command tree gives tab completion in the shell, and vtium-config's name is long to type.
- **This record decides:** vtium-config's commands become one tree of nodes, held as a table in the TUI's own contract, beside ADR-1403's interface tree and key table, and compiled into the same module. Dispatch, every help card, the man page, the Help tab's Commands and shell completion all come from it, so no help text is written twice. A key-table row that does what a command does names that command, so the TUI's F1 list and Help tab show the command's own summary and help, and the two run the same change function (D1). `help` after any command at any depth prints that node's card, as do `--help`, `-h` and `help` before the path; `--help TOPIC` keeps working (D2). A card has a title, a one-line summary, a usage line, then the node's subcommands or its arguments and options, an example and related commands, in that order. Bare `vtium-config` prints the root card, which lists the top commands in groups (D3). A new crate, `vtium-config-terminal`, finds the terminal's level of support: bare, partial or native (D4, D6). It probes the terminal only when standard output is that terminal and the process is in its foreground. It asks XTVERSION and DA1 in one batch, and XTGETTCAP in a second batch only when the first shows the terminal parses DCS strings. It waits at most one second, and always ends a batch with DA1 (D5). The card's text is the same at every level, and only its styling differs: plain on bare, bold, underline and the sixteen colors on partial, and on native a double-size title and curly underlines too (D7). vtium-config prints completion scripts for zsh, bash and fish, which ask vtium-config itself for each word, look and font set names included, and the packages install them (D8). A second name for vtium-config is the maintainer's choice (D9). No command, option, exit status or configuration key changes (D10).
- **Trades away:** Today's help text splits into one text per node, about 65 of them where 29 topics stand now, and every command's words move once, out of words.rs into the table, as the key table's words already live in theirs. That widens ADR-1514 D3's exception for tables to this one. Where the TUI and the command line name one operation differently, as Save and `install` do, both names stay and each side names the other, unless the maintainer chooses otherwise. The usage that prints every form on one page goes; that view moves to the man page. vtium-config gains a crate and about a second's worst-case wait before help prints on a terminal that never answers DA1. Keys typed while the probe runs are dropped, as `use-frit` drops them today. Completion runs vtium-config once for each Tab. The cards on native are drawn with sequences that only a picture can check, so they come to the maintainer as pictures.
- **One-way?** No. The tree, the cards and the probe are code. The completion scripts' install paths, and a second name if the maintainer picks one, are what packages and people's habits hold once a release ships them.
- **Probes:**
  - *Not confident (the short name):* the packages install a second name, `vtcfg`, a symbolic link to vtium-config, and every card, page and message keeps saying vtium-config. Do you want `vtcfg`? For: five letters where vtium-config has twelve, and no package in Arch Linux or Debian installs a file of that name. Against: it is one more name in `/usr/bin` to keep free, and a person who learns `vtcfg` meets `vtium-config` in every text. The other ways are `vtc`, which is shorter and more likely to collide with a later package, or no second name, leaving a shell alias to each person. Lean: yes, `vtcfg`.
  - *Not confident (the levels):* three levels, bare, partial and native. Bare sends no escape sequence. Partial uses what the terminal says it supports, through TERM, COLORTERM and its answers. Native is a vtium console, found by its answer to XTVERSION, and uses everything ADR-1000 lists as supported. Is that the split you want? For: native is decided by the terminal's own name, so vtium-config never guesses that another terminal draws double-size lines. Against: a terminal that draws double-size lines but is not vtium gets partial. Lean: yes.
  - *Not confident (the shells):* zsh, bash and fish. Lean: all three, because each script is a few lines that ask vtium-config for the words, and bash is the login shell most distributions give a new account.
  - *Not confident (one name or two):* some operations have one name in the TUI and another on the command line: Save and `install`, Show changes and `diff`, Edit as text and `edit`, Revert to saved and `revert`, and a configuration in the TUI where the command line says a draft (the table under "The TUI's model, and where it meets the command line"). Keep both names, with each side naming the other? For: you chose `install` for the command line and Save for the TUI, and renaming either changes what people and scripts type, or every TUI snapshot. Against: a person who learns Save in the TUI looks for `vtium-config save`. Lean: keep both, with the shared summary and each naming the other.
  - *Not confident (the root card):* bare `vtium-config` lists every top command with its one-line summary, in five groups, which takes 41 rows at 80 columns (D3's figure). The other way lists the commands by name only, in the same groups, in about 18 rows, which fits one 80×25 screen. Do you want the summaries? For: every card at every depth then lists its subcommands the same way, and a newcomer learns from the list what `flow` or `diff` does. Against: on an 80×25 console the list scrolls past its first screen. Lean: the summaries.
- **Inversion:** The decision sits between a parser library that owns the command line, its help and its completion, and today's hand parser with one flat page of help. vtium-config keeps its own parser and holds the command tree as data in the TUI's contract, so the tree gives the help, the man page and completion, and the TUI reads the same words. Help's styling sits between no styling and styling by guesswork from TERM. vtium-config asks the terminal, and uses double size and curly underlines only where the terminal says it is vtium.

## Context

vtium-config is the command-line tool that sets up the vtium console's displays, keyboards, fonts and settings, and opens a full-screen tool, its TUI, with `vtium-config tui` (ADR-1201). People type its commands often, and on 2026-12-08 the maintainer asked for its command line to be easier to learn and to type. The maintainer named four things (`basis`). Bare `vtium-config` prints several pages, where it should list the top commands. Help should follow the commands' own structure, with a consistent card at every depth. Help should use vtium's own formatting on a vtium console, found by probing the terminal. And the command tree should give tab completion. vtium-config's name is long to type, too. The maintainer then added that the command line should use "the same command tree that the tui I think uses 'behind the scenes'", so that the command line and the TUI read consistently. The maintainer also wants vtium-config to stay stable: this changes how the command line presents itself, and adds no configuration capability.

The section that follows records what exists today. The Decision then fits the request to the records that already govern vtium-config: ADR-1201 for its commands and its name, ADR-1403 D8 for the flow's commands, ADR-1206 for the TUI's terminal layer, ADR-1507 for the man page, ADR-1514 for where words live, and ADR-1402 for translation.

## What exists today

The gap-check read the code at integration 554742a26 (`basis`).

> Note 2026-12-16: since this date vtium-config's words use the terms of ADR-1520's dictionary, so several words that this section, D1 and D3 quote have changed. The command `head` is `display-group`, with `add`, `set`, `rm` and `active`, and the library's `look`, `head` and `rule` are `look`, `display-group` and `rule`. The usage's groups read "Display groups, rules and looks:" and "Drafts and snapshots:". File › History's sheet offers Use this snapshot where it offered Use this version. For one release `vtium-config head` still runs, and it prints a warning that names `display-group` (ADR-1520 D8). ADR-1407-commands.tsv holds today's words.

### The commands

`Command` in `crates/vtium-config-core/src/help/mod.rs` is one flat list of 29 words, in the order the usage prints them:

| Group, as D3 proposes it | Commands | Their subcommands and forms today |
|---|---|---|
| The draft | `flow`, `diff`, `get`, `set`, `edit`, `revert`, `new`, `update`, `install` | `set KEY VALUE` and `set --unset KEY`; the rest take options only |
| Heads, rules and looks | `head`, `rule`, `look` | `head add`, `set`, `rm`, `active`; `rule add`, `set`, `move`, `rm`; `look add`, `set`, `rm` |
| Drafts and earlier versions | `draft`, `history`, `restore`, `library` | `draft list`, `new`, `switch`, `rename`, `rm`; `restore` and `restore --default`; `library list`, `add`, `take` and `rm`, each of the last three taking `look`, `head` or `rule` |
| Fonts and resources | `fonts`, `check`, `preview`, `new-frit`, `remove-frit`, `use-frit`, `activate`, `deactivate`, `active` | `fonts --files`, `fonts --install-system FILE`; `new-frit FONT...`, `--from FILE`, `--template`; `activate --needed` |
| More | `tui`, `report` | `tui --macro FILE`, `--macro -`, `--live` |
| Steps a person does not type | `apply`, `activate-shipped` | `apply DIR` runs as root under `install`; packages run `activate-shipped` after an upgrade |

The maintainer's examples name real commands: `library list` exists, and `library take look NAME` copies a saved look into the draft. Today `look` there is an argument that the library arm of `FlowCli` in `crates/vtium-config-core/src/flowcli/mod.rs` matches by hand, not a command of its own.

`run` in `crates/vtium-config/src/cli.rs` dispatches the first word through `Command::from_name`, and each command parses the words after it by hand. The 56 usage forms are flat strings, such as `library take look|head NAME`, which the help prints and no parser reads. So the help and the parser can drift apart, and they have. The usage lists `library rm look|head|rule NAME` but not `library add rule N` or `library take rule N`, which the parser accepts, and the library's help text says rules in the library and removing an item do not work yet, though the parser runs both.

### Help

The help's words live in `crates/vtium-config-core/src/help/words.rs`, as ADR-1514 asks: for each command a form and a one-line summary for each of its usage lines, a paragraph of detail and one example. `TOPICS` pairs each command with its words.

- Bare `vtium-config` and `vtium-config --help` print the same usage (`usage`): the synopsis, two paragraphs, every one of the 56 forms with its summary, the drafts' paragraph, the seven exit statuses and the twelve options. That is 121 lines, and 161 rows wrapped at 80 columns. 37 lines are wider than 80 columns, the widest 383, a `look set` form that lists every option.
- `vtium-config --help COMMAND` prints that command's topic: its forms, its detail as one paragraph and its example. `--help about` prints the banner.
- `vtium-config help` and `vtium-config library help` are usage errors that end `Try vtium-config --help.`, and `-h` is an unknown option.
- Nothing is styled except the banner. The help prints the same bytes on a terminal and into a pipe.

ADR-1201 D2's table says bare `vtium config` at a terminal opens the TUI, and so does the reach column of the interface tree's `tui` node. The code prints the usage instead, and `NO_COMMAND` says so ("With no command, vtium-config prints its usage. To open the full-screen tool, run vtium-config tui."). This record settles the difference in the code's direction (D3, D10).

### The man page and the Help tab

ADR-1507 D5 and D6 decide that vtium-config(1) is generated from the same tables as `--help`. `tools/man/src/config.rs` builds it from `help::SYNOPSIS`, `help::DESCRIPTION`, `help::words::DRAFTS`, `help::EXIT_STATUS`, `help::topics()` and `options::VALUE_OPTIONS`, and `make man-check` fails when the committed `man/vtium-config.1`, 511 lines, is stale. The TUI's Help tab lists the commands from `help::topics()` too (`crates/vtium-config-tab-help/src/topics.rs`).

### The TUI's model, and where it meets the command line

The TUI and the command line are two models that share their lowest layer, the functions that change a draft's text.

- **What the TUI dispatches through.** ADR-1403's two tables are the TUI's contract. The interface tree, `ADR-1403-tree.tsv`, has 75 nodes, one for each tab, layer, menu and question. The key table, `ADR-1403-keys.tsv`, has 333 rows, each one key's meaning in one state, with the text F1 shows (`means`) and the button's name (`label`). A test compiles both into `crates/vtium-config-widgets/src/contract/text.rs`. The navigation module turns a key, a click or a menu item into an `Action` that names a row (`crates/vtium-config-core/src/ui/action.rs`). The tab answers with `Command`s, which are effects, changes and requests (`crates/vtium-config-core/src/ui/command.rs`). The menus' items are named in `crates/vtium-config-tui/src/menus/file.rs` and `menus/words.rs`.
- **Where the two meet.** An edit in the TUI is a `document::Change`, which `ConfEdit::apply` in `crates/vtium-config-core/src/document/conf.rs` turns into a call of `ops::rule_add`, `ops::head_add`, `ops::look_add` and the rest. `FlowCli` calls the same `ops` functions directly. Install and Save build the same install bundle for `apply`, and `activate` and the Fonts tab's Space both change the batch through `crate::batch`.
- **Where they part.** Nothing links a command to a row. No row, node or menu item names a command, `help::Command` names no row, and each side writes its own words for what is often one operation.

The operations that both sides offer, and their names on each:

| Operation | Command line | TUI |
|---|---|---|
| install the draft as /etc/vtium/vtium.conf | `install` | Save… (Ctrl+S) |
| show what differs from the installed file | `diff` | Show changes |
| open the draft in an editor | `edit` | Edit as text… |
| throw away the changes | `revert` | Revert to saved… |
| the user's copies of vtium.conf | `draft list`, `new`, `switch`, `rename`, `rm` | a configuration: File › New…, Open, Manage configurations… |
| earlier installed files | `history`, `restore` | File › History, Use this version |
| what the check finds | the problems `flow` lists | Problems (Alt+P) |
| a new look | `look add` | [n] new, on the Looks tab |
| a new font set | `new-frit` | [n] among the font sets, then the form |
| remove a font set | `remove-frit` | [r], which marks it for removal at the next save |
| let vtium use a resource | `activate`, `deactivate` | [Space] activate |
| a user's font as a system font | `fonts --install-system` | Install as a system font… |

The same word means different things in places. `use-frit` switches the console to a font set and keeps it, while the TUI's Use tries a look for 10 seconds and asks whether to keep it. `new` starts the draft over from the defaults, File › New… makes a new configuration, and [n] makes a new look or font set. Some operations exist on one side only. The TUI alone has Undo and Redo, Use with its countdown, Find and Read devices again. The command line alone has `library`, `report`, `preview` as a command, `apply` and `activate-shipped`.

### What vtium-config knows of the terminal

Five places find out about the terminal, each on its own:

- **`use-frit`** asks `is_vtium` in `crates/vtium-config-core/src/switch.rs`, which writes XTVERSION and DA1 to `/dev/tty` in raw mode through `Raw` and reads until DA1's reply or `WAIT`, one second. `Raw` holds SIGTERM, SIGHUP, SIGINT and SIGQUIT while the mode is raw, and drops unread input before it puts the mode back. `ask` there is the one batch reader.
- **The TUI** sends its start batch (`start` in `crates/vtium-config-tui/src/live/mod.rs`): XTVERSION, OSC 50's query, the kitty graphics query and XTWINOPS 14, ended by DA1. `Askers` in `crates/vtium-config-core/src/ui/shared.rs` pairs each reply with whoever asked. `decide` calls the terminal a vtium console when XTVERSION's text starts with `vtium(`.
- **`preview`** asks the kitty graphics query through `switch::ask` (`draws_pictures` in `crates/vtium-config/src/preview.rs`).
- **The banner** chooses its color depth from TERM and COLORTERM, and stays off under a non-empty NO_COLOR, with TERM unset or `dumb`, with `vtNNN`, `-m` and `-mono` names, and in a CJK locale (`plan` in `crates/vtium-config-core/src/banner.rs`).
- **The TUI's colors** are off under a non-empty NO_COLOR and with TERM unset or `dumb` (`enabled` in `crates/vtium-config-widgets/src/color.rs`).

The reply decoder, `Reply` in `crates/vtium-config-widgets/src/input.rs`, keeps DA1's reply as `Reply::Attributes` and drops its parameters, so nothing reads the terminal's conformance level or its color attribute. Nothing sends DA2, DECRQM or XTGETTCAP.

### What vtium answers

ADR-1000's features table lists DA1, DA2, DECRQM, XTVERSION and XTGETTCAP as supported (`query.da1`, `query.da2`, `query.decrqm`, `query.xtversion`, `query.xtgettcap`). It lists bold, dim, italic, underline, the underline styles SGR 4:0 to 4:5 with curly as 4:3, the underline color SGR 58 and 59, 256 colors and direct color, strike, overline, and the double-width and double-height lines DECDWL, DECDHL and DECSWL, all as supported. vtium answers DA1 with `CSI ? 62 ; 22 c` (22 is color), with 4 added when it is built with sixel, and XTVERSION with `vtium(VERSION)`. Its XTGETTCAP table answers `Smulx` (the underline styles) and `Setulc` (the underline color), among others. vtium starts each session with TERM=xterm-vtium and COLORTERM=truecolor.

### Shell completion

None exists. No file under `crates/`, `tools/`, `packaging/` or the Makefile writes or installs a completion script.

## Decision

### D1: one command tree, in the TUI's contract

- **The tree.** vtium-config's command line is one tree. The root is vtium-config itself, and each node is a word a person types: `library`, then `take`, then `look`. A node holds its word, its group (D3), its one-line summary, its paragraph of detail, its example, its arguments with what kind of value each takes, its own options, the key-table rows that do the same operation in the TUI, and either its children or the function that runs it.
- **Where it lives.** The tree is a third table of the TUI's contract, `ADR-1407-commands.tsv`, with the command-specific options in `ADR-1407-options.tsv`, both beside this record. The test that compiles ADR-1403's interface tree and key table into `vtium-config-widgets`' contract module compiles these two as well, and fails when the compiled module is stale, so all three tables reach the code the same way. Each node's function is bound in `vtium-config-core`, in a match on the node's path that a test checks covers every leaf. The text of each node lives in its row, as the key table keeps its `means` and `label` in its rows. This widens ADR-1514 D3's exception for tables to the command table, for the same reason: several readers show one entry, and splitting its text from the row would make two files say one thing. The card's fixed words, such as `Usage:`, stay in a words.rs.
- **The same operation reads the same in both.** The maintainer asked for the command line to use the same tree as the TUI, so that the two read consistently (`basis`). The TUI has no command tree of its own. Its interface tree arranges screens, and its key table names what each key does on each screen. So the command table becomes the one place that names an operation, and the TUI points into it:
  - A key-table row, or a menu item, that does what a command does names that command in a new column, `command`, such as `install` for [Ctrl+S] Save. A navigation key names none.
  - F1's list of keys and the Help tab show the command's summary under the row's own `means`, and add the line `On the command line: vtium-config install`.
  - The command's card adds the line `In the TUI: [Ctrl+S] Save, on any tab`, built from the rows that name it.
  - A test fails when a row names a command the table lacks, and when a command and a row that pair up do not change a draft the same way. For each pair, it applies the command and the row's `document::Change` to the same draft and compares the results. Both already end in the same `ops` functions.
  - Where the two sides name one operation differently, as Save and `install` do, both names stay and each names the other (the probe on one name or two). The table's `command` column then shows every such pair in one place.
  - An operation that one side alone offers, such as the TUI's Undo or the command line's `report`, stays on that side.
- **What the tree gives.** Dispatch walks the tree word by word and runs the node it ends on. Each help card (D3), the man page vtium-config(1), the Help tab's Commands and completion (D8) read the same tree. A usage line is built from the node's path, arguments and options, never written as a string, so the help names exactly the forms the parser takes.
- **Kinds become nodes.** Where a word picks what a command acts on, that word becomes a node, so it gets a card of its own. `library add`, `library take` and `library rm` gain the children `look`, `head` and `rule`, and `library take look NAME` is a path of four nodes. The words a person types do not change.
- **The global options** of `options::VALUE_OPTIONS`, such as `--configdir`, stay one table that every node takes before its words, as today.
- **The checks.** A test walks the tree and fails on a node without a summary, a detail or an example, on a node with neither children nor a function, on two children with one word, and on a line of any card wider than 80 columns. A second test runs every usage form that today's help lists through the new parser, and fails where one parses differently from today, so no command line changes meaning. The two library forms the help omits today are added to it.

> Note 2026-12-08: the build of C4 settles the shape of the links. The `command` column is the last column of `ADR-1403-keys.tsv`, after `page`. It holds the ids of the commands a row does, separated by a comma and a space, or `-` for none, so `n.view.looks` names `look.add, new-frit`. The generator refuses a row that names a command the command table lacks, a node with commands of its own, or one command twice. It also refuses a link from a row that is not supported or has no label, since the card shows the label as the key's name. A key's place on a card comes from the state of its row: `view` reads "on any tab", and `layer:save-changed` reads "in Save's review when vtium.conf changed on disk". Two rows that read alike on one card are named once. A menu item names its command through the row its action names, as Save… names `install` through `ctrl-s.view`. Show changes, Revert to saved… and History act no row of the table, so each has a row of its own in the File menu's state, keyed by the click on the item. A card names such an item by its path, as `File › Show changes`. New… needs no row, since its sheet's [Enter] Make names `draft.new`. Install as a system font… names no command. Its command line, `fonts --install-system`, is an option of a command that lists fonts. It installs at once through sudo, while the TUI keeps the install in the draft until Save. The test of the pairs plays each key in the TUI's headless driver and runs its command in vtium-config's binary, each on its own copy of one machine. It compares what the two copies' stores hold, which also covers pairs whose change is no `document::Change`, such as opening another configuration or saving. A question is answered yes. Show changes and `diff`, and History and `history`, change nothing, so the test lists them apart with that reason.

### D2: help at every depth

- **The ways to ask.** At any node, these print that node's card on standard output and exit 0:
  - `help` as the word after the node's path, as in `vtium-config library take look help`;
  - `--help` or `-h` anywhere among the node's words before `--`, as in `vtium-config library take look --help`;
  - `help` before the path, as in `vtium-config help library take look`.
- **`help` is a word only where a command would be.** vtium-config reads `help` as a request for help only when every word before it names a node. So `vtium-config look add help` prints `look add`'s card, and a look that is actually named help is written `vtium-config look add -- help`.
- **What stays.** `vtium-config --help` prints the root card, and `vtium-config --help TOPIC` prints the card of the top command TOPIC, as `--help library` does today. `--help about` still prints the banner and the version.
- **Topics that are not commands.** `vtium-config help options` prints the global options, `help exit-status` the exit statuses, and `help about` the banner. They are leaves of the tree with no function, so the man page and completion list them too.
- **A path that names no node.** `vtium-config help libary` writes `vtium-config: libary is not a command of vtium-config.` and the commands that the deepest matched node offers, in the order its card lists them, on standard error, and exits 2. `vtium-config libary` writes the same lines.
- **A usage error names the card.** A usage error ends with the deepest node the words reached: `Try vtium-config library take help.`, where today every error says `Try vtium-config --help.`.

> Edited 2026-12-09: alpha.15's code review found that `vtium-config libary` and `vtium-config help libary` named the same mistake in two wordings, neither a whole sentence, so both now write one sentence and list the commands in the card's order. The bullet read: "`vtium-config help libary` writes `vtium-config: no command libary` and the commands that the deepest matched node offers on standard error, and exits 2."

### D3: the help card

- **Its parts.** Every card has the same parts in the same order, and leaves out a part the node does not have:
  1. the title, the node's full path, as `vtium-config library take look`;
  2. the one-line summary, a sentence;
  3. `Usage:` and the node's usage line, or one line for each form where options change what it does, as `set KEY VALUE` and `set --unset KEY`;
  4. for a node with children, `Commands:` and one line for each child, its word and its summary;
  5. for a leaf, `Arguments:` and `Options:`, one entry each, the name in a column and what it is beside it;
  6. the paragraph of detail;
  7. `Example:` and one command line;
  8. `In the TUI:` and the key and screen where the TUI does the same, from the key-table rows that name the node (D1);
  9. `See also:` and the related nodes, by path without `vtium-config`;
  10. for a node with children, the line `vtium-config PATH COMMAND help shows a command's help card.`
- **Width.** A card wraps its text to the terminal's width, up to 80 columns, and to 78 columns when standard output is not a terminal, as the usage does today. A usage line too long for the width breaks before an option, and its later lines are indented under the command's first argument. vtium-config never starts a pager.
- **The root card.** Bare `vtium-config`, `vtium-config help` and `vtium-config --help` print the root card. It lists the top commands in five groups, each with its summary, then two lines on getting more. `apply` and `activate-shipped` stay out of the list, because a person does not type them: `install` runs `apply` under sudo, and packages run `activate-shipped`. Each has a card, `vtium-config apply help`, and the man page lists both. Bare `vtium-config` exits 0, as today.
- **At 80 columns.** The root card, as the probe on the root card leans:

```text
vtium-config
Sets up the vtium console's displays, keyboards, fonts and settings.

Usage: vtium-config COMMAND [ARG]...

Your draft, the copy of vtium.conf that commands change:
  flow         show how the draft connects displays and input devices
  diff         show how the draft differs from the installed vtium.conf
  get          show a setting's value in the draft
  set          change a setting in the draft
  edit         edit the draft in your editor
  revert       throw away the draft's changes
  new          start the draft over from the defaults
  update       bring a change made to the installed vtium.conf into the draft
  install      check the draft and install it as /etc/vtium/vtium.conf
Heads, rules and looks:
  head         add, change or delete a head
  rule         add, change, move or delete a rule
  look         add, change or delete a look
Drafts and earlier versions:
  draft        list, make, switch, rename or delete drafts
  history      list the earlier vtium.conf files that installs replaced
  restore      copy an earlier vtium.conf into the draft
  library      keep looks, heads and rules outside any draft
Fonts and resources:
  fonts        list the font sets and font files
  check        check a font set or a vtium.conf
  preview      show a preview of each font
  new-frit     make a font set from fonts, in your draft
  remove-frit  remove a font set, in your draft
  use-frit     switch the running console to a font set
  activate     let vtium use a font, color scheme or other resource
  deactivate   stop vtium using a resource
  active       list the resources vtium may use
More:
  tui          open the full-screen tool
  report       collect what a bug report needs into one document
  completion   print the script that completes vtium-config's words in a shell

vtium-config COMMAND help shows a command's help card.
vtium-config help options, help exit-status and help about show the rest.
```

  The card a node with children prints, `vtium-config library help`:

```text
vtium-config library
Keeps looks, heads and rules outside any draft, in ~/.config/vtium/library.conf.

Usage: vtium-config library COMMAND [ARG]...

Commands:
  list   list the saved looks, heads and rules
  add    save a look, head or rule from the draft
  take   copy a saved look, head or rule into the draft
  rm     delete a saved item

Example: vtium-config library add look big

vtium-config library COMMAND help shows a command's help card.
```

  And a leaf three levels down, `vtium-config library take look help`:

```text
vtium-config library take look
Copies a saved look into the draft.

Usage: vtium-config library take look NAME

Arguments:
  NAME   the look's name, as vtium-config library list shows it

The look stays in the library, and the draft gets a copy of it.

Example: vtium-config library take look big

See also: library list, library add look, look set
```

  The words in these figures show the layout. The build writes each node's words, which the maintainer reads in its branch.

### D4: three levels of terminal support

vtium-config-terminal (D6) gives the terminal one of three levels. Each level says which features a styled output may use:

| Level | When | What output may use |
|---|---|---|
| bare | standard output is not a terminal; TERM is unset or `dumb`; the process is not in the terminal's foreground; or vtium-config cannot open `/dev/tty` | no escape sequence at all |
| partial | any other terminal that is not a vtium console | bold, dim and underline (SGR 1, 2, 22, 4 and 24), and the sixteen colors (SGR 30 to 37 and 90 to 97) where the terminal has color; the curly underline (SGR 4:3) and its color (SGR 58 and 59) where XTGETTCAP answers `Smulx` and `Setulc` |
| native | a vtium console, whose XTVERSION answer starts with `vtium(` | everything partial may use, plus the curly underline and its color, italic (SGR 3), and the double-width and double-height lines (ESC # 3 to 6), which ADR-1000 lists as supported |

- **Color is a separate switch.** A non-empty NO_COLOR turns color off at every level and keeps the attributes, as the TUI does under ADR-1206 D10. A terminal counts as having color when DA1's reply carries 22, or when TERM and COLORTERM say so by the rules the banner uses today. Monochrome names such as `vt220`, `-m` and `-mono` mean no color.
- **What a level is not.** A level describes the terminal, and every caller decides how to use it. The levels are fixed by what vtium's own help needs today. A later use, such as the TUI drawing curly underlines, reads the same level.

### D5: how vtium-config probes

- **When it probes.** vtium-config probes only when it prints a help card or the banner, and only when every condition holds:
  - standard output is a terminal;
  - `/dev/tty` opens, and its device number is standard output's, so the probe asks the terminal the card goes to;
  - vtium-config's process group is that terminal's foreground group, so a read or write cannot stop it with SIGTTIN or SIGTTOU;
  - TERM is set and is not `dumb`. A TERM of `linux` or `linux-*` names the kernel's own console, which answers neither XTVERSION nor XTGETTCAP, so vtium-config takes partial from TERM there and sends nothing.

  Otherwise the level comes from the environment alone: bare under the first three, and partial from TERM otherwise. Commands that print results never probe, so a script's output never depends on the terminal.
- **The first batch.** vtium-config puts `/dev/tty` in raw mode through the crate's raw-mode guard, which holds the signals that end the process and puts the mode back when it ends, as `Raw` does today. It writes XTVERSION (`CSI > q`) and DA1 (`CSI c`), and reads until DA1's reply. Every terminal of the VT100 line answers DA1, and replies come in the order of the queries, so no reply to this batch comes after DA1's. An XTVERSION reply that starts with `vtium(` makes the level native, and the probe ends.
- **The second batch.** When the first batch brought an XTVERSION reply that names another terminal, that terminal parses DCS strings, since its reply was one. vtium-config then asks XTGETTCAP for `Smulx` and `Setulc` (`DCS + q 536d756c78 ; 536574756c63 ST`) and DA1 again, and reads until DA1's reply. A terminal that did not answer XTVERSION gets no DCS string at all, so a terminal that does not parse DCS never shows one as text.
- **The wait.** Each batch waits at most `WAIT`, the one second that `use-frit` and the TUI already use. A terminal of the VT100 line answers within one round trip, so the wait matters only on a terminal that answers nothing. Then vtium-config takes the level from TERM alone.
- **No stray bytes.** When the reading ends, the guard drops every byte still unread before it puts the mode back. So the shell's prompt never shows a reply, and keys typed during the probe are lost. A reply that arrives after the one-second wait can still reach the shell. The bound makes that rare, and the conditions above keep the probe off the terminals most likely to answer slowly or not at all.
- **Once per run.** vtium-config probes at most once per run, before it writes the card, so the card's bytes never mix with the queries.

> Note 2026-12-08 (the terminal crate built): the build of vtium-config-terminal settled two readings of this section. First, one deadline covers both batches, so the probe waits at most one second in all, as the summary says, where a wait of `WAIT` for each batch could take two. The second batch goes only when the time left is longer than the first batch's round trip, since its replies take about as long and a reply after the wait would reach the shell; otherwise the level comes from the first batch's answers and TERM. Second, the probe does not compare device numbers: `/dev/tty` opened has a device number of its own on Linux, so it is never standard output's, and the condition cannot hold as written. The probe asks instead that both standard output and the opened `/dev/tty` report this process's group as the foreground group. Only a process's controlling terminal reports it, and a process has one, so the two are the same terminal, and the process is in its foreground.

### D6: the terminal crate

- **The crate.** A new crate, `crates/vtium-config-terminal`, holds what vtium-config knows of the terminal it runs in. Its name follows the `vtium-config-*` crates, which make up vtium-config. It is not named `vtium-term`, which is the terminal emulator's core. It is a clean seam in ADR-1513's sense: its parts already exist in four crates, and each part answers one question.
- **What moves into it.** `Raw`, `ask` and `WAIT` from `switch.rs`; the parsing of replies from `vtium-config-widgets`' `input.rs`, which gains DA1's parameters and XTGETTCAP's reply; the color rules of `banner::plan` and `color::enabled`; and the levels and the probe of D4 and D5. The decoder that tells keys from replies in the TUI stays in `vtium-config-widgets` and calls the crate's reply parser.
- **Who uses it.** The help cards and the banner use the level. `use-frit` and `preview` use its batch reader, as they use `switch::ask` today. The TUI's live console module sends its start batch through the crate's queries and parses the replies with it, and `Askers` keeps pairing replies with whoever asked, as ADR-1206 D2 decides. None of these callers changes what it does.
- **Tests.** A test terminal, a pair of pipes, answers each batch as vtium, as another terminal or not at all, and the tests check the level, the bytes written, that nothing is written in the cases D5 excludes, and that the mode comes back.

### D7: styled help

- **The same text at every level.** A card's text is the same at every level, and only the escape sequences around it differ. A test renders every card at each level, removes the escape sequences and the second row of a double-height title, and compares the result with the bare card.
- **What each part uses:**

| Part of the card | bare | partial | native |
|---|---|---|---|
| title | plain | bold | a double-height line (ESC # 3, then ESC # 4 on the next row, with the same text), bold; bold on one row where the title is wider than half the columns |
| headings (`Usage:`, `Commands:`) | plain | bold, in the heading's color | bold, in the heading's color |
| a command's word, in lists and usage | plain | bold | bold |
| a placeholder, such as NAME or KEY | plain, already in capitals | underlined; curly where the terminal answered `Smulx` | a curly underline (SGR 4:3) in the placeholder's color (SGR 58) |
| an option, such as `--dry-run` | plain | in the option's color | in the option's color |
| the example | plain | in the example's color | in the example's color, italic |
| `See also:` and the last line | plain | dim | dim |

- **Colors by role.** The card's colors come from the TUI's role table in `vtium-config-widgets`' `roles.rs`, through four new roles: heading, placeholder, option and example. Each takes one of the console's sixteen colors by SGR number, so the person's palette applies, and none is blue, which the TUI keeps off black. The roles add no key to vtium-config.conf.
- **The banner** keeps its own art and its own rules for when it shows, and reads its color depth through the crate.
- **The man page** stays plain roff. The man reader styles it.

### D8: shell completion

- **The shells.** zsh, bash and fish, as the probe on the shells leans.
- **One source.** `vtium-config completion zsh`, `completion bash` and `completion fish` print a short script for that shell. Each script asks vtium-config for the candidates at the cursor with a hidden node, `vtium-config complete -- WORD...`, which takes the words typed so far and prints one candidate a line, each with its summary after a tab where the shell shows summaries. So the scripts hold no command names and never go stale against the binary. A test fails when a committed script differs from what `completion SHELL` prints.
- **What `complete` offers.** At a node with children, it offers their words; after a node's words, its options and then its arguments, by the kind of value the tree gives each:
  - a setting's key, from vtium-settings' key table;
  - a look or a head, from the current draft;
  - a draft, from the drafts' folder;
  - a font set, from the font sets' folder;
  - a saved item, from the library;
  - a rule number, from the current draft;
  - a file or a folder, which `complete` hands back to the shell's own file completion.
- **What `complete` never does.** It never runs sudo or the font helper, never probes the terminal, never writes a file and never opens the TUI. When it cannot read a file it prints nothing and exits 0, so a Tab never shows an error.
- **Where the scripts go.** The scripts are committed under `crates/vtium-config/completions/`, because a cross-built package cannot run the binary it builds. `make install-tree` installs them, and so every package does: `/usr/share/zsh/site-functions/_vtium-config`, `/usr/share/bash-completion/completions/vtium-config` and `/usr/share/fish/vendor_completions.d/vtium-config.fish`. Each script registers the second name too, when D9 gives one.
- **`vtium config`.** Tab after `vtium config ` needs a script for vtium's own command line, which this record does not cover.

### D9: a second, shorter name

- **What the probe leans.** The packages install `/usr/bin/vtcfg`, a symbolic link to `vtium-config`, through `make install-tree`. vtium-config runs the same under either name, and the cards, the man page, the messages and the docs keep saying `vtium-config`, so there is one name to search for. vtium-config(1) names `vtcfg` in its NAME section, and the man page installs under both names.
- **What else was weighed.** `vtium config`, which already works through vtium's hand-off (ADR-1201 D12), is as long as `vtium-config`. `vtc` is shorter, but a three-letter name in `/usr/bin` is more likely to collide with a later package. A shell alias costs nothing and collides with nothing, but each person writes it. Renaming the binary would break every script, the packages, the sudo rule and ADR-1201 D12, and was not weighed further.
- **No name, if the maintainer says so.** Then D8's scripts register `vtium-config` alone, and the docs show a shell alias.

### D10: what stays

- **The commands.** Every word, option and form a person types today runs as it does today. Only `help`, `-h` and the paths of D2 gain a meaning, and each was a usage error before.
- **The exit statuses** of `help::EXIT_STATUS` stay as they are.
- **vtium-config.conf** gains no key, and no environment variable or option sets the level.
- **The TUI's keys and labels.** No key, label, screen or menu item of the TUI changes. F1 and the Help tab gain the command's summary and the line that names it.
- **ADR-1201 D2** says bare `vtium config` at a terminal opens the TUI, and so does the interface tree's `tui` node in its reach column. When this record is accepted, that row of ADR-1201 gains a dated note, and the `tui` node's reach column is corrected: bare `vtium-config` prints the root card, and `vtium-config tui` opens the TUI, as the code already does.
- **ADR-1514 D3** gains the command table beside the key table among the tables that keep their own text, with a dated note, when this record is accepted.
- **Translation.** The command table's text is translated as the key table's is, in ADR-1402's later slice for vtium-config.

### D11: the build

Each card proves the capability it names. They come in this order, and C5 can run beside C1 to C4, since it owns other files:

- **C1, the tree.** `ADR-1407-commands.tsv` and `ADR-1407-options.tsv` with every command, today's words on the nodes they belong to, their compilation into the contract module, and the parser and dispatch walking the compiled tree. It proves that every form today's help lists parses as it does today, and that the tree's test of D1 holds.
- **C2, the cards.** Bare cards at every depth, the root card, the ways to ask of D2, the topics, the usage errors that name a card, and the man page and the Help tab reading the tree. It proves the three cards of D3 and the paths of D2 as snapshots, and that `--help TOPIC` still prints each topic.
- **C3, the words.** A summary, a detail and an example for every node that C1 left with its parent's words. It proves the tree's test with no node borrowing its parent's text, and the man page regenerated.
- **C4, the TUI pointing into the tree.** The key table's `command` column for every row that does a command's operation, F1's and the Help tab's summary and `On the command line:` line, the card's `In the TUI:` line, and the test that applies each pair to one draft. It proves each pair in the gap-check's table changing a draft the same way, and F1 and the card naming each other for Save and `install`. It follows C2.
- **C5, the terminal crate.** `vtium-config-terminal`, its levels and its probe, with `use-frit`, `preview`, the banner and the TUI moved onto it. It proves D5 against the test terminal, and that the TUI's and `use-frit`'s own tests pass unchanged.
- **C6, the styled cards.** D7's styling at each level. It proves the text-equality test of D7, and a picture of the three cards of D3 on a vtium console for the maintainer.
- **C7, completion.** `complete`, the three scripts, the staleness test and the install paths. It proves each shell completing the root, a three-level path and a look's name, in a pseudo-terminal with each shell.
- **C8, the second name,** if the maintainer chooses one. It proves the link in the install tree and in the packages, and completion under that name.

## Consequences

### Positive

- A person learns vtium-config one level at a time. Bare `vtium-config` lists 28 commands in 41 rows, in place of 161 rows, and `help` after any command answers where the person already is.
- The help, the man page, the Help tab and completion cannot drift from the parser, because each reads the tree the parser walks. The mismatch the gap-check found in the library's help cannot happen again.
- Help on a vtium console shows what vtium draws: double-size lines and curly underlines.
- The terminal's answers are read in one crate, so a later feature that depends on the terminal asks the crate.
- Tab completes commands, options and the draft's own names in three shells.
- An operation the TUI and the command line share has one summary and one help text, and each side names the other, so a person who knows one finds the other.

### Negative

- Every command's words move once, and about 35 new nodes need words they do not have today. The man page and the Help tab's snapshots move with them.
- On a terminal that never answers DA1, help waits up to a second before it prints, and keys typed during the probe are lost.
- `help` becomes a reserved word after a node's path, so a look or head named help needs `--`.
- Each Tab starts vtium-config once, which reads the draft. On a slow disk a Tab after `look set ` takes as long as `vtium-config flow` takes to start.
- The native styling can only be judged in a picture, so C6 adds pictures for the maintainer.

### Neutral

- The TUI keeps its own start batch and its own decisions, and only the reading of replies moves into the crate.
- vtium's own command line, `vtium --help` and `vtium config`'s completion are not covered here.
- The use cases that the TUI's help is generated from are a different help, of tasks rather than commands, and this record does not change them.

## Alternatives Considered

- **The tree as Rust data with its words in words.rs, apart from the TUI.** This record's first draft kept the tree in `vtium-config-core` beside the flat list it replaces, with every text in a words.rs. It keeps ADR-1514 D3 as it is, but the TUI would still say what an operation does in its own words, and nothing would show where the two sides drift. The maintainer asked for the two to share one tree, so the tree joins the TUI's contract.
- **One tree for screens and commands.** The interface tree and the command tree could merge into one, each node a screen and a command at once. They arrange different things: a screen holds many operations behind many keys, and a command path names one operation. A merged tree would force a screen for every command and a command for every screen, and change every TUI snapshot. The command table and the key table's `command` column join them where they meet, and nowhere else.
- **Rename one side, so each operation has one name.** The command line could gain `save` for `install`, or the TUI could say Install for Save. The maintainer chose both names on 2026-11-05 and 2026-11-27, and either rename breaks what people type or every snapshot. The probe on one name or two asks the maintainer.

- **A parser library, such as clap, with its completion generator.** clap would parse, print help and generate completion scripts from one definition. It was not chosen for four reasons. Its help is printed in its own layout, so the cards' styling at three levels would be written around it anyway. Its strings live in its attributes or builder calls, where ADR-1514 wants each in a words.rs. vtium-config's parser has rules of its own that would need rewriting: root's refusals, options before the command, and the internal steps. And the library and its dependencies would add to a binary that every install ships. The tree in D1 is a small table, and the parser that walks it is the one vtium-config already has.
- **Keep the flat list and add `help` as an alias of `--help`.** This is the smallest change, but the cards would stop at the first word, and the help and parser would keep drifting apart.
- **Name only, in the root card.** The root card lists the commands by name in their groups, in about 18 rows, and each summary waits for the command's card. It fits one 80×25 screen, but the root card would then differ from every other card. The probe on the root card asks the maintainer.
- **Styling from TERM alone.** TERM says what terminfo entry to use, not which terminal is drawing, and a session through ssh or a terminal multiplexer often names an entry the terminal does not match. TERM alone could not tell a vtium console from another terminal, which native needs.
- **Probe every terminal, the kernel's console included, and parse whatever comes.** A terminal that does not parse DCS strings may print one as text, and the kernel's console answers neither query that matters. D5 sends a DCS string only to a terminal that has just sent one.
- **Cache the level between runs.** A file under `$XDG_RUNTIME_DIR`, keyed by the terminal's device, would save the probe on later runs. A terminal can change under the same device, as when a person attaches a multiplexer, and the probe costs one round trip, so the cache was not worth its staleness.
- **Static completion scripts that hold the whole tree.** They need no call to vtium-config for commands, but they hold a copy of the tree that goes stale whenever the binary changes. Dynamic values, such as look names, would still need a call. One `complete` node keeps the logic in Rust, where it is tested.
- **A level set by the person,** an option or an environment variable that forces bare, partial or native. It would add a knob, which the maintainer asked not to add. NO_COLOR and a pipe already turn styling down, and the probe's answers decide the rest.
