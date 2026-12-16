---
contract: adr/v1
kind: decision
verb: constrain
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "We don't need to start each sentence with 'the' and using 'it' makes it excessive and ambiguous at the same time. Adding the conclusion at the end on restarts is hard too. ASD-STE100"
    via: "the maintainer's review of vtium-config's screens on the picture sheet, 2026-12-15, on the Save review screen, which says \"Fonts it activates or deactivates\" and \"The vtium on each VT does not read this folder, so nothing restarts.\"; relayed by the steering session"
  - operator: aaronsb
    level: directed
    said: "'a keyboard no rule names' - that's the claudlish. I'll use the phrase \"ASD-STE100\" for a hint on fixing these phrases. ASD-STE100"
    via: "the same review, 2026-12-15, on the Flow tab, which says \"policy open: a keyboard no rule names types into the active terminal\""
  - operator: aaronsb
    level: directed
    said: "ASD-STE100 - this is hard because the ui and we don't have any baselines at all are generally correct. it's all in the wording on the pages that have correct intent."
    via: "the same review, 2026-12-15, on the failure screen; the maintainer marked four screens not approved for their wording and judged their layouts and intent correct"
  - operator: aaronsb
    level: directed
    said: "vtium-config first [the rule covers every word vtium shows a person; the first rewording covers vtium-config's crates, and vtium's own messages follow later]"
    via: "the steering session's question tool, 2026-12-15; the option's label and the bracketed text were written by the steering session, and the maintainer chose that option"
  - operator: aaronsb
    level: guided
    said: "maybe it's ASD-STE100 with a 'soft edge' on some wording. that invites creeping scope though"
    via: "in conversation with the steering session, 2026-12-15, after the scope question; the two allowances of D3 are the steering session's and this record's reading of that soft edge, not the maintainer's words"
  - operator: aaronsb
    level: directed
    said: "I think a dictionary of terms plus plain words. this way we have a core vocabulary that is common and known."
    via: "the steering session's question tool, 2026-12-15, in answer to this record's first probe, which leaned to STE's own dictionary; D2's dictionary file, its format and the check it allows are this record's reading of that answer"
  - standard: "ASD-STE100 Simplified Technical English, the ninth issue, 15 January 2025, by ASD (Aerospace, Security and Defence Industries Association of Europe), free on request and on Zenodo (https://doi.org/10.5281/zenodo.23666005, CC BY-NC-ND 4.0). Read on 2026-12-15 only through ASD's own pages, https://asd-ste100.org/about_STE.html and https://asd-ste100.org/STE_faq.html: STE is a set of writing rules and a controlled dictionary; 53 writing rules in 9 sections cover word choice, grammar, sentence structure and style; the dictionary approves about 900 words, in general each with one meaning and one part of speech, and lists about 1,200 words that are not approved, with alternatives; a writer may use technical nouns and technical verbs of the subject field, which the dictionary does not list; words that end in -ing are usually not permitted, except as a technical noun or a dictionary word such as opening (n) or during (prep); procedures use the imperative and the active voice, descriptions the active voice, and the passive only where the agent is unknown; a condition the reader must know comes first; short sentences and one topic per sentence are among its principles; controlled source text makes translation easier. The standard's own text could not be read: Zenodo refused this machine's requests on 2026-12-15 (HTTP 403, then 404 with Retry-After). So the 20-word and 25-word limits, the three-word limit on noun clusters, the rule against leaving out articles, and every rule number in this record come from secondary accounts (Wikipedia's article on STE, read the same day), not from the source."
  - evidence: "integration at 96d3e5aae, read 2026-12-15: crates/vtium-config-tui/src/save/words.rs holds \"The vtium on each VT does not read this folder, so nothing restarts.\" and `format!(\"{kinds} it activates or deactivates\")`; crates/vtium-config-tab-flow/src/words.rs holds \"policy closed: vtium ignores a keyboard no rule names\" and \"policy open: a keyboard no rule names types into the active terminal\". Counted as lines that open with `pub const`, `pub fn` or `pub static` in the words.rs files of each crate: vtium-config-core 734, vtium-config-tui 297, vtium-config-tab-flow 252, vtium-config-tab-looks 224, vtium-config-tab-fonts 127, vtium-config-tab-effects 124, vtium-config-macro 58, vtium-config 42, vtium-config-tab-settings 29, vtium-config-tab-help 21 and vtium-config-widgets 6; vtium's other crates hold 46 words.rs files. The key table, docs/architecture/platform/ADR-1403-keys.tsv, has 337 rows, each with a `means` and a `label`; ADR-1407-commands.tsv has 61 rows, each with a `summary`, a `detail` of up to a paragraph and an `arg-means`; ADR-1407-options.tsv has 111 rows, each with a `means`. The Settings tab shows each key's description from crates/vtium-settings/src/keys.rs at the foot of its right pane."
  - evidence: "the same tree: `make strings-check` (tools/strings) reads the .rs files of the crates that tools/strings/crates.tsv lists and fails on where a text lives and on its form: a string of more than one word outside a words.rs, an unused or undocumented item, an unnamed placeholder, a line break, a test that repeats a text, and a whole word that tools/strings/forbidden.tsv lists. It reads no TSV table's text, and it checks nothing about how a sentence reads. crates/AGENTS.md's \"Strings on screen\" sets nine rules for on-screen words, and its rule 6 sends a writer to docs/AGENTS.md's Writing rules, which are written for pages and comments."
  - evidence: "the words.rs files of vtium-config's crates at 81cb72f17, read 2026-12-15 for the starting dictionary: three words stand for a term in texts on screen and are right in no other meaning there. \"monitor\" stands for a display in crates/vtium-config-tab-flow/src/edit/words.rs and crates/vtium-config-core/src/report/words.rs; \"directory\" stands for a folder in eight texts of crates/vtium-config-core/src/words.rs and one of its report/words.rs, against 57 uses of \"folder\" in 15 files; \"takes effect\" uses the word effect, which names a filter on the Effects tab, in four texts. Other words carry two meanings and are right in one of them: \"path\" names a Flow tab path, a file's path and a device selector; \"preview\" names vtium-config's own preview and a live trial on a VT; \"undo\" names [Ctrl+Z] and a restore; \"version\" names a release and an earlier file of History; \"filter\" names an effect and the Fonts tab's list filter; the Flow tab calls a head a terminal. The word \"config\" appears on screen as a word of its own only inside the command \"vtium config\"."
  - operator: aaronsb
    level: guided
    said: "it might be that we want to adopt the code and config file too for these terms."
    via: "chat with the steering session, 2026-12-15, after the dictionary's draft; D8's order of the work, its migration and its scope are this record's reading of the two statements"
  - operator: aaronsb
    level: directed
    said: "having consistency all the way through is important"
    via: "chat with the steering session, 2026-12-15, after the steering session explained the costs: a code rename is internal, a configuration rename is a format change that needs vtium to read both spellings for a while or a `version` bump that vtium-config rewrites, and nothing renames silently in a wording card"
  - evidence: "the tree at 4120cb447, read 2026-12-15 for D8: tools/strings/dictionary.tsv's `config` and `code` columns name, for each of the 41 terms, the spelling and the place. 23 terms agree on screen, in the configuration and in the code. 14 differ in the configuration or the code, among them font set (`frit`: the key `font-frits`, the file NAME.vtfrit, the commands new-frit, use-frit and remove-frit, the struct `Frit`), color scheme (`palette`: the key, the option and the file NAME.palette; `Scheme` in the code), input device (`input` in `[rules]`, `Device` in crates/vtium-config-core/src/flow.rs), configuration (`Config` in crates/vtium-settings/src/config.rs) and live trial (`trial` and `preview`, both in the draft's MANIFEST and in the code). 4 more differ on screen alone. crates/vtium-settings/src/parse/parser.rs accepts only `version = 1`. crates/vtium-settings/src/outcome.rs's `scope` gives a missing or unknown `version` the whole file, so vtium keeps only the `policy` lines and drops every head, look and rule. The same function gives a renamed head key (`Problem::Renamed`: `on-loss`, `rescue`, `profile`) its line alone and a renamed section (`[profile NAME]`, `[guards]`) its section, with a message that names the new spelling. vtium reads neither old spelling as the new one."
  - precedent: ADR-1514
  - precedent: ADR-1402
  - precedent: ADR-1403
  - precedent: ADR-1407
  - precedent: ADR-1505
  - precedent: ADR-1510
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "I think a dictionary of terms plus plain words. this way we have a core vocabulary that is common and known."
    via: question tool, 2026-12-15, steering session 8fb25dae
    covers: [the dictionary]
  - operator: aaronsb
    said: "Yes (Recommended) [the command table's details are on-screen words under this record, so their sentences follow its rules]"
    via: "question tool, 2026-12-15, steering session 8fb25dae; the option's label was written by the steering session, and the maintainer chose that option"
    covers: [the help's longer text]
  - operator: aaronsb
    said: "it might be that we want to adopt the code and config file too for these terms."
    via: chat, 2026-12-15, steering session 8fb25dae
  - operator: aaronsb
    said: "having consistency all the way through is important"
    via: chat, 2026-12-15, steering session 8fb25dae
  - operator: aaronsb
    said: "head (Recommended) [the screens say head where the Flow tab said terminal; a head is what one or more displays show: its terminal, VT and look]"
    via: question tool, 2026-12-15, steering session 8fb25dae; the option's label and the bracketed text were written by the steering session, and the maintainer chose that option
  - operator: aaronsb
    said: "live trial (Recommended) [trying a configuration on the console before k keeps it is a live trial; preview keeps one meaning, the Looks card's pane that shows how a look draws]"
    via: question tool, 2026-12-15, steering session 8fb25dae; the option's label and the bracketed text were written by the steering session, and the maintainer chose that option
  - operator: aaronsb
    said: "route (Recommended) [the Flow tab's link from an input to a head to a display is a route, as in Add route; path means a file's path, and the path: selector and font-paths keep their spelling]"
    via: question tool, 2026-12-15, steering session 8fb25dae; the option's label and the bracketed text were written by the steering session, and the maintainer chose that option
  - operator: aaronsb
    said: "snapshot (Recommended) [an earlier copy of vtium.conf that File › History lists is a snapshot; version means a release or format number only]"
    via: question tool, 2026-12-15, steering session 8fb25dae; the option's label and the bracketed text were written by the steering session, and the maintainer chose that option
  - operator: aaronsb
    said: "1. yes [file names such as NAME.vtfrit take the term's spelling]"
    via: chat, 2026-12-15, steering session 8fb25dae
    covers: [file names]
  - operator: aaronsb
    said: "2. yes [accept ADR-1520 and merge it]"
    via: chat, 2026-12-15, steering session 8fb25dae
  - operator: aaronsb
    said: "the problem is that it's costly to rename this and 'head' is a weird term. I don't say 'my laptop's got a bad head' I say 'my laptop has a bad display' (or screen, or panel etc)"
    via: question tool, 2026-12-15, steering session 8fb25dae
  - operator: aaronsb
    said: "I think we use 'display' and 'display group'"
    via: chat, 2026-12-15, steering session 8fb25dae
  - operator: aaronsb
    said: "how about 'policy open: keyboards that are unidentified in policy go to the active terinal'"
    via: question tool, 2026-12-15, steering session 8fb25dae
observable:
  - The four vtium-config screens that the maintainer marked not approved for their wording on 2026-12-15 show reworded text, and the maintainer approves them on the picture sheet
  - "`make strings-check` fails on a words.rs item that holds a sentence of 26 words, and on one whose sentence opens with \"It\", and passes on \"This terminal is not a vtium console.\""
  - "`make strings-check` fails on a words.rs item of a reworded crate that says \"monitor\", names the dictionary's term \"display\" in its message, and passes on the same text in a crate not yet reworded"
  - tools/strings/dictionary.tsv holds each term that more than one screen uses, and the maintainer has reviewed it
  - docs/contributing/strings.md's section "How the words read" lists the two allowances and the hard rules, and links the dictionary
  - tools/strings/dictionary.tsv's `config` and `code` columns name, for each term, the spelling and the place that the configuration and the code use today, and each card that renames a spelling writes the term into the cell it settles
  - "After a configuration card renames a key or a section, vtium runs a vtium.conf that holds the old spelling as written, `vtium check-config` warns on that line and names the new spelling, and vtium-config's Save writes the new spelling"
status: accepted
date: 2026-12-15
deciders:
  - aaronsb
related: [ADR-1514, ADR-1402, ADR-1403, ADR-1407, ADR-1505, ADR-1510]
---

# ADR-1520: The words vtium shows a person follow ASD-STE100's writing rules and use vtium's dictionary of terms and plain words

## Summary

- **Decided:** Every word that vtium, vtium-config or one of vtium's other programs shows a person follows the writing rules of ASD-STE100 Simplified Technical English (STE), its ninth issue (D1, D2). In place of STE's dictionary, vtium keeps a dictionary of its own terms, tools/strings/dictionary.tsv. Each row gives a term, its one meaning on vtium's screens, and the words not to use for it. Every other word is a plain common word in one meaning (D2). The words are the items of the words.rs files, the text columns of the key table and of the command and option tables, and vtium-settings' key descriptions (D1). The soft edge is a closed list of two allowances, both from STE's own scope. A label is not a sentence and may stay terse, and vtium's terms and names are STE technical nouns (D3). Anything outside these two allowances is a change to this record, not a call in a card (D3). Inside a sentence, seven hard rules hold, among them one statement per sentence, at most 20 words in an instruction and 25 in a description, and the fact before the conclusion (D4). `make strings-check` gains three rules in a slice of the build: a sentence of more than 25 words, a sentence that opens with "It", or with "This" before a verb, and a word that the dictionary lists as one not to use. Review on the picture sheet holds the other rules (D5). The rewording starts with the four screens the maintainer rejected, which are its first acceptance. Then one card for each of vtium-config's crates and one for the three tables reword the rest, and one bless writes the shared screen goldens again. vtium's own crates follow in a later card (D6). docs/AGENTS.md's Writing rules keep governing pages and comments, and this record governs on-screen words (D7). Each term of the dictionary also has one spelling in vtium's configuration files, its command lines and its code. The screens are reworded first. A configuration rename comes next, in a card of its own that carries the file's migration: vtium reads the old spelling with a warning for one release. Code renames follow the configuration's, and a wording card never renames a key or an identifier (D8).
  > Edited 2026-12-15: the maintainer asked for the configuration and the code to take the terms too (`considered`, the third and fourth entries). The bullet ended at "this record governs on-screen words (D7).", and the record governed only the words on screen.
- **Trades away:** On-screen text reads plainer and more uniform, and sometimes longer, because a sentence splits in two and a noun comes back where "it" stood. A term keeps its one word even where a colleague would say another, as "display" stays where "monitor" comes to mind. Outside the dictionary, the writer and review judge whether a plain word is common and used in one meaning, so that part rests on judgment and not on a list. The text follows STE's writing rules but not STE's dictionary, so it is not STE in the standard's full sense. The dictionary is a file that someone keeps: a new term, or a change to one, is a reviewed change. Each card moves the snapshots of its crate, and the last bless moves most of vtium-config's screen goldens. The 20-word limit for an instruction, the voice, the noun clusters and the "-ing" forms stay with review, because a tool cannot check them without false alarms. One spelling all the way through makes each configuration rename a format change. Each one needs a card of its own, a release in which vtium reads both spellings, and a line in the release notes, and a person who keeps a vtium.conf edits it or lets vtium-config's Save rewrite it. A code rename moves no picture, but it can touch hundreds of files.
  > Edited 2026-12-15, with D8: the last three sentences are new.
- **One-way?** No. This record governs wording only, and a later rewording is the same kind of edit. The cost is the rewording itself, about 1,900 words.rs items and three tables, and the snapshot and golden moves it brings. A configuration rename (D8) is a format change. It is cheap to take back only during the release that reads both spellings.
  > Edited 2026-12-15, with D8: the last two sentences are new.
- **Probes:**
  - *Not confident (the dictionary):* Besides vtium's own names, every word on screen is a word STE's dictionary approves, in the one meaning it approves, so "start" and not "begin", and "check" only as a noun (D2). Answer in a word: dictionary, or plain words. For: the dictionary is half of STE and what makes one word mean one thing, and without it the soft edge grows a third allowance on the first card. Against: a writer looks each word up in STE's PDF, and some idiomatic words go. Lean: dictionary.
  - *Confident (the help's longer text):* The command table's details, the paragraph about each command that the help, the cards and the man page show, are on-screen words under this record, so each sentence there keeps to 25 words (D1). Answer in a word: yes, or no. For: a person reads them on screen in `vtium-config help` and on a card. Against: they are paragraphs, closer to a page than to a screen line, and the man page is a page. Lean: yes.
  - *Not confident (file names):* One spelling all the way through also reaches the names of files, so a font set's file NAME.vtfrit and a color scheme's file NAME.palette take the term's spelling when their configuration cards run (D8). Answer in a word: yes, or keys only. For: the name a person types in a path matches the word on screen. Against: for one release vtium looks for each such file under two names, and every guide and script that names the old file goes stale. Lean: yes.
- **Inversion:** The decision sits between two ends. At one end, on-screen words follow docs/AGENTS.md's Writing rules, which a writer applies by ear, and the four rejected screens were written under them. At the other end, STE holds every string, labels included, so every key hint and column heading gains articles and verbs. vtium writes each sentence by STE's writing rules, in its own terms and plain words, and lets a label and vtium's names stand as STE itself lets them.

## Context

On 2026-12-15 the maintainer reviewed four of vtium-config's screens on the picture sheet and marked all four not approved for their wording. The layouts and the intent were correct (`basis`). The Save review screen says "The vtium on each VT does not read this folder, so nothing restarts.", which puts an article before a name and leaves its point to the end of the sentence. Its heading "Fonts it activates or deactivates" uses "it" for a noun the screen never states. The Flow tab says "policy open: a keyboard no rule names types into the active terminal". There a relative clause has lost its "that", and the keyboard is said to type. The maintainer named ASD-STE100 as the hint for each fix.

ASD-STE100 Simplified Technical English is a controlled form of English that the aerospace industry built for maintenance manuals, and that other industries now use for technical text. It has two parts: writing rules for grammar and style, and a dictionary of approved words, each in general with one meaning and one part of speech. A writer may also use the technical nouns and technical verbs of the subject field. The ninth issue, of January 2025, is the current one, and ASD gives it away free. This record could read ASD's own pages about the standard, but not the standard itself (`basis`). So the record states which facts come from ASD and which from secondary accounts.

Today two sets of rules govern on-screen words. crates/AGENTS.md's "Strings on screen" sets nine, such as the topic first, the reader's words and keys in brackets, and its rule 6 sends a writer on to docs/AGENTS.md's Writing rules. Those rules are written for pages and comments, and a writer applies them by ear. `make strings-check` checks where a text lives and its form, and a list of forbidden words, but nothing about how a sentence reads (`basis`). The maintainer chose to cover every word vtium shows a person, with vtium-config's crates reworded first. The maintainer also asked for a "soft edge" on some wording, and named the risk that a soft edge lets the scope creep (`basis`). Asked whether on-screen words should come from STE's dictionary, the maintainer chose a dictionary of vtium's own terms plus plain words, so that vtium has "a core vocabulary that is common and known" (`basis`).

After reading the dictionary's draft, the maintainer asked whether the code and the configuration file should take these terms too. The steering session explained the costs, and the maintainer answered that "consistency all the way through is important" (`basis`). Today 23 of the dictionary's 41 terms agree on screen, in the configuration and in the code. 14 differ in the configuration or the code, as font set does, which the configuration calls a frit, and 4 differ on screen alone (`basis`).

## Decision

### D1: which words

- **Every word vtium shows a person.** The rule covers the strings on screen that ADR-1514 D3 defines: vtium-config's screens, its command output and errors, check-config's messages, the console's notices, its on-screen display and panic screen, and warn and error log lines. Those strings live in the words.rs files.
- **The tables' text.** It also covers the text columns of the tables whose rows the help, the cards and the man page show: `means` and `label` in ADR-1403's key table, `summary`, `detail` and `arg-means` in ADR-1407's command table, and `means` in its option table. It covers each key's description in vtium-settings' `keys.rs`, which the Settings tab shows. An `example` column holds a command, which is not words.
- **Not words.** A name, a key, a value, a path, a command and an escape sequence enter a text as they are, as ADR-1514 D3 says. Info, debug and trace lines, panic messages and tests stay out, as there.

### D2: STE's writing rules, and vtium's dictionary of terms

- **The writing rules.** On-screen words follow STE's writing rules. STE's rule for technical verbs applies as STE writes it, because it is part of STE and not an allowance. vtium's own technical verbs, such as install and activate, are terms of the dictionary.
- **vtium's dictionary of terms.** vtium keeps a dictionary of its own terms in `tools/strings/dictionary.tsv`. A term is a word or a short phrase that names one vtium thing, such as look, font set, head, draft, install or live trial. Each row holds the term, its one meaning on vtium's screens in a plain sentence, and the words not to use for it. STE's dictionary pairs its words the same way, as it gives "start" for "begin". A term is used only in its one meaning, and a word that a row lists as one not to use never stands for that term. The file starts with the terms that more than one of vtium-config's screens uses.
- **Plain words.** Every word that is not a term is a plain common word, used in one meaning. A writer picks the word that a person who has never seen vtium knows, and uses it in that meaning on every screen. Review holds this rule, because no list holds the plain words.
- **The dictionary is a closed list.** A text uses a vtium term only if the dictionary has its row. Adding a term or changing its meaning is a reviewed change to the file, and never a call in a card. A card that needs a new term proposes the row in its own change, and review accepts or refuses the row with the text that uses it. So the soft edge stays the two allowances of D3, and the dictionary grows only by review.
- **The format and the place.** The file is a table with a header line, `term`, `meaning`, `not`, `config` and `code`, and one row a line with the five columns separated by tabs. The `not` column lists words or phrases separated by ", ", and may be empty. The `config` and `code` columns give the spelling that the configuration and the code use for the thing today, then where, or `—` where the thing has no name there (D8). Lines that start with `#` are comments. The file lives in `tools/strings/`, beside `crates.tsv` and `forbidden.tsv`, because `make strings-check` reads it there (D5), as it reads those two.
  > Edited 2026-12-15, with D8: the item described a table of three columns: "The file is a table with a header line, `term`, `meaning` and `not`, and one row a line with the three columns separated by tabs."
- **The ninth issue by name.** The rule names the ninth issue of STE, of January 2025. A later issue is adopted by an edit to this record, because a new issue can change a writing rule.

> Edited 2026-12-15: the record first proposed STE's own dictionary, and the maintainer chose a dictionary of terms plus plain words: "I think a dictionary of terms plus plain words. this way we have a core vocabulary that is common and known." D2 was titled "STE, the ninth issue", and its first and third items read: "**The writing rules and the dictionary.** On-screen words follow STE's writing rules and use the words its dictionary approves, each in the meaning and part of speech it approves. Where the dictionary approves a synonym, the writer uses that word, as 'start' for 'begin'. STE's rule for technical verbs applies as STE writes it, because it is part of STE and not an allowance." and "**The dictionary stays outside the tree.** STE's licence (CC BY-NC-ND 4.0, and ASD's copyright) keeps a copy of its dictionary out of vtium's tree. A writer reads the dictionary in ASD's PDF." Its second item ended "because a new issue can change a rule or a dictionary entry."

> Added 2026-12-15: the maintainer chose four of the dictionary's terms through the question tool (`considered`, the fifth to eighth entries), and the steering session made a fifth call. Each row of tools/strings/dictionary.tsv now holds its choice.
>
> - **head.** A head is what one or more displays show: its terminal, its VT and its look. Every screen says head, and the Flow tab no longer calls a head a terminal.
> - **live trial.** vtium on a VT that runs a changed configuration until [k] keeps it is a live trial. Preview keeps one meaning: the picture in vtium-config's own window, such as the Looks card's pane that shows how a look draws.
> - **route.** The Flow tab's link from an input device to a head to a display is a route, as in `Add route`. Path means a file's path, and the `path:` selector and the key `font-paths` keep their spelling.
> - **snapshot.** An earlier copy of vtium.conf that File › History lists is a snapshot. Version names only a release or a format number.
> - **undo.** Undo means only [Ctrl+Z], and putting back an earlier file is restore. The steering session told the maintainer that it would take this reading unless the maintainer said otherwise, and the maintainer did not object. So the record holds it as the steering session's call, and `considered` has no entry for it.
>
> The code renames that follow, by D8's order, are the Flow tab's names that say terminal for a head and path for a route, the module that runs a route's live trial, and History's module `versions` and type `Version`. The dictionary's `code` column names each one. In the configuration, the draft's MANIFEST line `preview` asks for a live trial, and the command table's group `versions` holds history and restore. A configuration card decides whether either takes the term (D8). D3's key hint `[a] Add path` and the label in the first alternative, `[a] Add a path`, now say route.
>
> Edited 2026-12-15: the maintainer replaced head as a word on screen, after judging the reworded screens: "'head' is a weird term. I don't say 'my laptop's got a bad head' I say 'my laptop has a bad display'", then "I think we use 'display' and 'display group'" (`considered`, the ninth and tenth entries). A screen says display wherever a person means a display, and display group for what vtium.conf writes as `[head NAME]`: one terminal with its VT and its look, shown on one or more displays. By D8, the configuration and the code take display group too, in a card of their own that carries the migration; until then they keep head. The item said head on every screen.

- **Articles in a sentence.** STE asks a writer not to leave out words, articles included, to shorten a sentence, as secondary accounts give the rule. So "the" stays where a sentence needs it. A name takes no article, so "vtium", not "the vtium". A sentence that opens with who acts, such as "vtium" or "Save", also does not open with "the". The maintainer's objection to a "the" at the start of each sentence is met that way.

### D3: the soft edge, two allowances

The soft edge is a closed list of exactly two allowances, and both come from STE's own scope.

1. **A label is not a sentence.** ASD describes STE's writing rules as rules for grammar, sentence structure and style, and this record reads them as rules for sentences. A label, a menu's or a tab's name, a key hint such as `[a] Add route`, a field name such as `Font set`, a column heading, and a label before a value, such as `More errors: 3`, are not sentences. They may stay terse, and an article or a verb may drop there. A label still uses vtium's terms, its names and plain words. When a text holds a label and then a sentence, as "policy open: …" does, the part after the label is a sentence and follows D4.
2. **vtium's terms and names are technical nouns.** The dictionary's terms and vtium's names of things are STE technical nouns and technical verbs. The terms include font set, look, head, VT, vtlook, install and activate, and the names include batch.conf, Save, Live trial, and each configuration key, command and file name. A term enters a text only in the meaning that its row gives (D2), and a name enters as it is written (D1). ASD's page on the ninth issue says that it introduced the designations technical nouns and technical verbs. Every other word is a plain common word in one meaning (D2).

Anything outside these two allowances is a change to this record, not a call in a card. A card that finds a text it cannot write under D2 to D4 reports the text to the steering session, and the steering session brings it to the maintainer as a proposed edit to this record. The maintainer named scope creep as the risk of a soft edge, so the list stays closed until the maintainer opens it.

### D4: the hard rules inside a sentence

Seven rules hold in every sentence on screen. They are the STE rules, and two rules of vtium's own, that the four rejected screens broke. The rest of STE's writing rules apply too, as STE writes them.

| Rule | Where it comes from |
|---|---|
| One statement per sentence: one instruction, or one fact. | STE's one instruction per sentence in a procedure, and one topic per sentence in a description. |
| At most 20 words in an instruction, and at most 25 in a description. A `{name}` placeholder and a key in brackets count as one word each. | STE's limits for procedural and descriptive sentences, as secondary accounts give them. The way the placeholders count is vtium's. |
| The active voice, and the imperative for an instruction: "Press [Ctrl+S] to save.", not "The draft can be saved with [Ctrl+S]." | STE: the imperative and the active voice in a procedure, the active voice in a description, and the passive only where the agent is unknown. |
| An "it" or a "this" refers only to a noun in the same text, and only where no other noun could be meant. A sentence never opens with "It". "This" opens a sentence only before its noun, as in "This terminal". | vtium's own, from the maintainer's words on the Save review screen. A screen line is read alone, so its pronoun's noun must be on that line. |
| No noun cluster of more than three words. A vtium term or name counts as one word. | STE's limit on noun clusters, as secondary accounts give it. |
| No "-ing" form of a verb. A word that only ends in "-ing", such as "during" or "string", is not one, and neither is a vtium name that holds one. | STE: "-ing" forms are usually not permitted. |
| The fact first, then the reason or the result. Write "Save restarts no console. vtium does not read this folder.", not "vtium does not read this folder, so nothing restarts." A condition that the reader needs before acting still comes first. | STE: a condition the reader must know comes first, and a description gives its main point first. crates/AGENTS.md's rule 1, the topic first. |

Two rewordings show the rules at work. The Flow tab's line becomes "policy open: if no rule names a keyboard, vtium sends that keyboard's keys to the active terminal." There the condition comes first and vtium acts. The Save review's line becomes the two sentences of the last row of the table. The card that rewords each screen writes its final text, and the maintainer judges it (D6).

### D5: what the check holds, and what review holds

A check is added only when every text it fails breaks a rule. A check that would fail correct text, so that a correct text needs a marker comment to pass, is not added. A slice of the build adds three rules to `make strings-check`, which already reads every words.rs item:

- **A long sentence.** The check splits each text into sentences at a ".", "!" or "?" followed by a blank or the end. It fails on a sentence of more than 25 words, and counts a placeholder as one word. A tool cannot tell an instruction from a description without false alarms. So the check holds every sentence to 25 words, which every instruction over 25 words breaks as well, and review holds instructions to 20.
- **An opening "It" or "This".** The check fails on a sentence whose first word is "It". It fails on one that opens with "This" or "That" directly before a verb from a short list the check keeps, such as "is", "means", "makes", "lets" and "can". So "This terminal is not a vtium console." passes, as crates/AGENTS.md's rule 5 needs.
- **The tables.** The same slice reads the text columns that D1 names, in the three tables and in vtium-settings' key descriptions once vtium-settings is covered. Each failure names the table, the row's id and the column.
- **A word the dictionary rules out.** The check reads `tools/strings/dictionary.tsv` and fails on a text that holds a word or phrase from a row's `not` column. It matches whole words in any case, the way it matches `forbidden.tsv`'s rows, so it passes over a name such as the option `--frits`. Its message names the term to write and the term's meaning, as "says \"monitor\". Write \"display\": a monitor or a panel that a port of the graphics card drives, and that a head shows on." The rule holds only the crates and tables that a card has reworded (D6), so a crate's old text does not fail before its card runs.
- **Why the dictionary rule has no false alarms.** A row's `not` column lists only words that are never right on vtium's screens, in any meaning. A word that is right in another meaning stays out of the column, and review holds it. "check" is one such word, because it is right as a verb and as a noun. "config" is another, because the command `vtium config` holds it as a word of its own, and so is "preview", which names vtium-config's own preview. So every text that the rule fails misuses a word. A `not` word that turns out to be right somewhere makes its row wrong, and the fix takes the word out of the column. A marker comment never fixes it.
- **The forbidden list beside the dictionary.** `forbidden.tsv` keeps the words that are wrong in every covered crate today, such as book and chapter, and a word that the rewording finds wrong without a term to stand for. A word that both files list, such as frit, stays in `forbidden.tsv` until every crate is reworded, and then leaves it.

> Edited 2026-12-15: with STE's dictionary replaced by vtium's own (D2), the dictionary rule above replaced this item: "**Words with no approved meaning.** A word that STE's dictionary does not approve in any meaning, such as 'begin', becomes a row of `tools/strings/forbidden.tsv` when a card removes it from vtium's text. The row's source names ASD-STE100. vtium writes each row itself as the rewording finds the word, and never copies the dictionary's list. A word that the dictionary approves in one part of speech only, such as 'check', stays with review, because a whole-word match would fail its approved use." D5 then added two rules, not three.

Review holds the rest: one statement per sentence, 20 words in an instruction, the voice, a pronoun's noun inside a sentence, the noun clusters, the "-ing" forms, the fact first, whether a term keeps its one meaning and a plain word is common and keeps one meaning, and whether a text is a label. The author reads each text it changed against D2 to D4. The maintainer judges the screens on the picture sheet, as ADR-1505 sets for V3.

### D6: the build

ADR-1505's slices name what each slice proves.

1. **The four rejected screens.** One card rewords the texts of the four screens the maintainer rejected on 2026-12-15, wherever their words.rs items live. The maintainer judges the four on the picture sheet. Their approval is the first acceptance of the rewording, and it tests the rules on real screens before about 1,900 items move.
2. **The check.** One card on tools/strings adds D5's two sentence rules and its dictionary rule, and reads the three tables' text columns. Each new rule fails on a planted text first. The three rules hold only the crates and tables that a card has reworded, so the gate stays green while the rewording runs. Each later card adds its crate to that list in the same change, as ADR-1514's crates.tsv grew. A text the rules fail is reworded, and never given a marker comment.
3. **vtium-config, one card for each crate.** One card for each crate rewords its words.rs items and writes its own snapshots again. The crates are vtium-config-core (about 730 items), vtium-config-tui (about 300), tab-flow (250), tab-looks (225), tab-fonts (125), tab-effects (125), vtium-config-macro (58), vtium-config (42), tab-settings (29), tab-help (21) and vtium-config-widgets (6). Two cards never reword the same crate at once.
4. **The three tables.** One card rewords the text columns of ADR-1403's key table and ADR-1407's command and option tables, and writes the compiled tables, the man pages and the help again.
5. **One bless of the shared screens.** vtium-config's screen goldens under crates/vtium-config/tests/screens/ show words from many crates. So they are written again once, after the crate cards and the tables land, and not by each card. The maintainer then judges the moved screens on the picture sheet.
6. **vtium's own crates, later.** A later card rewords the words.rs files of vtium's other crates, the console's included, and vtium-settings' key descriptions, as the maintainer chose.
7. **crates/AGENTS.md.** Rule 6 of "Strings on screen" sends a writer of on-screen words to this record and to docs/contributing/strings.md, in place of docs/AGENTS.md's Writing rules.
8. **The configuration and the code, after the screens.** D8 orders their renames, each in a card of its own. Added 2026-12-15, with D8.

### D7: how this record relates to the other rules

- **docs/AGENTS.md's Writing rules** govern pages, comments, commits and records. This record governs the words vtium shows a person. Where the two differ for on-screen words, this record holds. For example, the Writing rules let "it" stand for a thing that the previous sentence named, and ask for sentences of varied shape. On screen, D4's pronoun rule and STE's uniform sentences hold.
- **crates/AGENTS.md's "Strings on screen"** keeps its rules, such as the topic first, the reader's words, things named in full, a key in brackets and one line for each message. Its forbidden words stay. This record adds how a sentence reads.
- **ADR-1514** keeps deciding where the words live and the check's other rules. This record adds what a words.rs text says and two rules to the check that ADR-1514 D5 built.
- **ADR-1510** keeps deciding what an older vtium does with a newer file. D8's configuration renames follow its rules for a format change: a line in the release notes, and the older form read where that is cheap.
- **ADR-1402** translates vtium's text through gettext, with the English as the key. ASD says that controlled source text makes translation easier, because the words and the sentence forms vary less. No translation ships yet, so this rewording costs no translator any work. ADR-1402's count form, `More errors: 3`, is a label under D3's first allowance.

### D8: one spelling on screen, in the configuration and in the code

> Added 2026-12-15, after the maintainer's two statements (`considered`, the third and fourth entries). Until then the record governed only the words on screen. A configuration key, a command and a file name entered a text as written (D1, D3), and the record said nothing about the spellings in vtium's configuration files or its code.

- **One spelling.** Each term of the dictionary has one spelling, used on screen, in vtium's configuration and command lines, and in its code. The configuration is vtium.conf and the other files that vtium and vtium-config read and write: batch.conf, a font set's file, a vtlook, a color scheme's file and a draft's MANIFEST. Their section names, keys, the words a value takes and the names of the files all count. So do the fields of `vtium-config flow --json`, and the commands and options of ADR-1407's tables. The code is the names of crates, modules, types, fields and functions. Each place writes the spelling in its own form, as `pointer-theme` in a key and `POINTER_THEME` in the code.
- **What keeps its spelling.** A name from outside vtium keeps its spelling, such as Rust's `Path`, udev's `ID_PATH` and a name that a cited specification gives. A word in another meaning is not the term: `filter_map` names no effect, and udev's monitor socket names no display. A program's name, such as vtium-config, stays as it is.
- **Where each term stands.** The dictionary's `config` and `code` columns give the spelling that each place uses today, and where (D2). A row that differs from its term is work for a card. The card that renames a spelling writes the term into the cell it settles.
- **The order of the work.** The screens come first, in this alpha's rewording cards (D6). A configuration rename comes next, only in a card of its own that carries the file's migration. The release notes say what changed and how to update a file, as ADR-1510 D1 asks. Code renames follow the configuration's. For a term whose configuration spelling changes, they wait for that card. For a term whose configuration already agrees, they wait for the rewording cards of the crates that the rename reaches.
- **A wording card renames no name.** A wording card never renames a key, a section, a command, a file or an identifier. It writes each name as the name stands (D3), and it reports a name that differs from its term.
- **The migration: one release that reads both spellings.** For one release after a configuration card, vtium reads the old spelling of a key, a section or a value as the new one. `vtium check-config` warns on that line and names the new spelling, and vtium-config's Save writes the new spelling over the old one. In the next release vtium stops reading the old spelling. It then reports a `Problem::Renamed` that names the new spelling, as it does today for `profile` and `[profile NAME]`. A renamed command or option works the same way: for one release the old word still runs, and it prints a warning that names the new word.
- **Why not a `version` bump.** vtium-settings accepts only `version = 1`. A missing or unknown version takes the whole file down to its `policy` lines (`basis`). The console reads /etc/vtium/vtium.conf at boot, before anyone runs vtium-config. So vtium would still need to read version 1's spellings beside a `version = 2`, and the bump would add a rewrite step. An older vtium that meets a version 2 file keeps only its policy lines, and drops every head, look and rule. An older vtium that meets a renamed key drops only that line (ADR-1510 D2), and one that meets a renamed section drops only that section. So `version` stays the mark of a change in the file's structure, one that an older vtium cannot read safely. A new spelling is not such a change.
- **Output that a script reads.** `vtium-config flow --json` states its own `version`. A renamed field there raises that version, because a script reads no warning.

## Consequences

### Positive

- A writer and a reviewer judge a text against named rules, so a review finding names the rule that the text breaks.
- One word means one thing on every screen, and a sentence carries one fact, so a person reads a screen line once.
- The check fails on the three faults it can find without false alarms: a long sentence, an opening "It", and a word that the dictionary rules out. It also fails on them in the three tables.
- The terms live in one file in the tree, so a writer, a reviewer and the check read the same list.
- Translators of ADR-1402's catalogs get source text with fewer forms to translate.
- A term reads the same on a screen, in vtium.conf and in the code. A person who learns a word on a screen finds it in the file, and a contributor finds the code by that word (D8).

### Negative

- The rewording touches about 1,900 items and three tables, and moves most of vtium-config's snapshots and screen goldens.
- Whether a plain word is common and keeps one meaning is a human call. Two writers can pick different plain words for one thing until review, or a new term, settles it.
- The dictionary needs keeping. A card that rewords a crate may propose rows, and each row is a reviewed change.
- vtium's text follows STE's writing rules and not STE's dictionary, so vtium does not claim that its text conforms to STE.
- Some on-screen text grows longer, because one sentence becomes two and a noun replaces a pronoun. That works against crates/AGENTS.md's rule of one line for each message at 80 columns, and a card resolves it by moving a fact behind a key, as that rule says.
- The rules rest in part on secondary accounts of STE until someone reads the ninth issue itself. A rule there that differs from this record's account is a correction to this record.
- Each configuration rename is a format change. It brings a release in which vtium reads two spellings, a warning, a line in the release notes and, a release later, a `Problem::Renamed` message to keep (D8).
- Until a term's configuration card runs, a screen can show a key or a file name in a spelling that the term replaces, because a name enters a text as written (D3).

### Neutral

- vtium's docs keep their own Writing rules, so the help's longer text, which the man page shares with the screen, follows this record and reads plainer than the pages around it.
- The dictionary grows as the rewording cards find terms, and the forbidden list keeps the words that no term stands for.

## Alternatives Considered

- **docs/AGENTS.md's Writing rules alone, applied with more care.** These are the rules the four rejected screens were written under. They suit a page that explains, and they ask a writer to judge by ear. The maintainer asked for STE because the result read poorly.
- **STE's own dictionary,** which this record first proposed. Every word on screen would be one that STE's dictionary approves, in the meaning it approves. A writer would look each word up in ASD's PDF, and no check could read the list, because STE's licence keeps it out of vtium's tree. STE's dictionary also holds general words, so it says nothing about vtium's own terms. The maintainer chose a dictionary of vtium's terms plus plain words, which gives vtium "a core vocabulary that is common and known" (`basis`).
- **Plain words with no dictionary.** Every word would be a common word in one meaning, judged by the writer. But "one meaning" with no list to check it against drifts with each writer, as the screens show today, where "monitor" stands beside "display" and "directory" beside "folder" (`basis`). The dictionary fixes the terms, where drift costs the most.
- **STE for every string, labels included.** Each key hint, field name and column heading would gain articles and verbs, as in `[a] Add a route`, and cost columns on an 80-column screen. STE's writing rules govern sentences, so D3's first allowance keeps labels terse.
- **A commercial STE checker in the gates.** A checker would read every rule, dictionary included. But it would add a dependency and a licence to the gate line, and ASD endorses no checker and says that no tool replaces the standard.
- **The screens alone.** The configuration and the code would keep their spellings, and only the screens would follow the dictionary. That costs no format change. But a person would read "font set" on a screen and type `frit` in the file. The maintainer asked for consistency all the way through (`basis`).
- **A `version = 2` of vtium.conf, which vtium-config rewrites.** D8 gives the reasons against it. vtium would still read version 1 at boot, and an older vtium would drop every head, look and rule of the new file.
- **A rename inside a wording card.** The rename would ride with the text that names the key. But it would change a format with no migration, in a card whose checks cover only words. So D8 keeps every rename in a card of its own.
- **A mechanical check of every rule,** with a part-of-speech tagger for voice, noun clusters and "-ing" forms. A tagger fails correct text, such as "is installed" read as a passive where it states a condition, and each such failure needs a marker comment. D5 adds a check only where every failure is a real fault.
- **A copy of STE's dictionary in the tree,** as an approved list the check reads. It would make the dictionary mechanical. But STE's licence forbids derivatives, and a list of about 900 words with their meanings and parts of speech is one.
