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
  - standard: "ASD-STE100 Simplified Technical English, the ninth issue, 15 January 2025, by ASD (Aerospace, Security and Defence Industries Association of Europe), free on request and on Zenodo (https://doi.org/10.5281/zenodo.23666005, CC BY-NC-ND 4.0). Read on 2026-12-15 only through ASD's own pages, https://asd-ste100.org/about_STE.html and https://asd-ste100.org/STE_faq.html: STE is a set of writing rules and a controlled dictionary; 53 writing rules in 9 sections cover word choice, grammar, sentence structure and style; the dictionary approves about 900 words, in general each with one meaning and one part of speech, and lists about 1,200 words that are not approved, with alternatives; a writer may use technical nouns and technical verbs of the subject field, which the dictionary does not list; words that end in -ing are usually not permitted, except as a technical noun or a dictionary word such as opening (n) or during (prep); procedures use the imperative and the active voice, descriptions the active voice, and the passive only where the agent is unknown; a condition the reader must know comes first; short sentences and one topic per sentence are among its principles; controlled source text makes translation easier. The standard's own text could not be read: Zenodo refused this machine's requests on 2026-12-15 (HTTP 403, then 404 with Retry-After). So the 20-word and 25-word limits, the three-word limit on noun clusters, the rule against leaving out articles, and every rule number in this record come from secondary accounts (Wikipedia's article on STE, read the same day), not from the source."
  - evidence: "integration at 96d3e5aae, read 2026-12-15: crates/vtium-config-tui/src/save/words.rs holds \"The vtium on each VT does not read this folder, so nothing restarts.\" and `format!(\"{kinds} it activates or deactivates\")`; crates/vtium-config-tab-flow/src/words.rs holds \"policy closed: vtium ignores a keyboard no rule names\" and \"policy open: a keyboard no rule names types into the active terminal\". Counted as lines that open with `pub const`, `pub fn` or `pub static` in the words.rs files of each crate: vtium-config-core 734, vtium-config-tui 297, vtium-config-tab-flow 252, vtium-config-tab-looks 224, vtium-config-tab-fonts 127, vtium-config-tab-effects 124, vtium-config-macro 58, vtium-config 42, vtium-config-tab-settings 29, vtium-config-tab-help 21 and vtium-config-widgets 6; vtium's other crates hold 46 words.rs files. The key table, docs/architecture/platform/ADR-1403-keys.tsv, has 337 rows, each with a `means` and a `label`; ADR-1407-commands.tsv has 61 rows, each with a `summary`, a `detail` of up to a paragraph and an `arg-means`; ADR-1407-options.tsv has 111 rows, each with a `means`. The Settings tab shows each key's description from crates/vtium-settings/src/keys.rs at the foot of its right pane."
  - evidence: "the same tree: `make strings-check` (tools/strings) reads the .rs files of the crates that tools/strings/crates.tsv lists and fails on where a text lives and on its form: a string of more than one word outside a words.rs, an unused or undocumented item, an unnamed placeholder, a line break, a test that repeats a text, and a whole word that tools/strings/forbidden.tsv lists. It reads no TSV table's text, and it checks nothing about how a sentence reads. crates/AGENTS.md's \"Strings on screen\" sets nine rules for on-screen words, and its rule 6 sends a writer to docs/AGENTS.md's Writing rules, which are written for pages and comments."
  - precedent: ADR-1514
  - precedent: ADR-1402
  - precedent: ADR-1403
  - precedent: ADR-1407
  - precedent: ADR-1505
agent:
  name: Claude
  model: claude-opus-5-5
observable:
  - The four vtium-config screens that the maintainer marked not approved for their wording on 2026-12-15 show reworded text, and the maintainer approves them on the picture sheet
  - "`make strings-check` fails on a words.rs item that holds a sentence of 26 words, and on one whose sentence opens with \"It\", and passes on \"This terminal is not a vtium console.\""
  - docs/contributing/strings.md's section "How the words read" lists the two allowances and the hard rules
status: proposed
date: 2026-12-15
deciders:
  - aaronsb
related: [ADR-1514, ADR-1402, ADR-1403, ADR-1407, ADR-1505]
---

# ADR-1520: The words vtium shows a person are written in ASD-STE100 Simplified Technical English, with two allowances from STE's own scope

## Summary

- **Decided:** Every word that vtium, vtium-config or one of vtium's other programs shows a person is written in ASD-STE100 Simplified Technical English (STE), its ninth issue: its writing rules and its dictionary (D1, D2). The words are the items of the words.rs files, the text columns of the key table and of the command and option tables, and vtium-settings' key descriptions (D1). The soft edge is a closed list of two allowances, both from STE's own scope. A label is not a sentence and may stay terse, and vtium's names of things are STE technical nouns (D3). Anything outside these two allowances is a change to this record, not a call in a card (D3). Inside a sentence, seven hard rules hold, among them one statement per sentence, at most 20 words in an instruction and 25 in a description, and the fact before the conclusion (D4). `make strings-check` gains two rules in a slice of the build: a sentence of more than 25 words, and a sentence that opens with "It", or with "This" before a verb. Review on the picture sheet holds the other rules (D5). The rewording starts with the four screens the maintainer rejected, which are its first acceptance. Then one card for each of vtium-config's crates and one for the three tables reword the rest, and one bless writes the shared screen goldens again. vtium's own crates follow in a later card (D6). docs/AGENTS.md's Writing rules keep governing pages and comments, and this record governs on-screen words (D7).
- **Trades away:** On-screen text reads plainer and more uniform, and sometimes longer, because a sentence splits in two and a noun comes back where "it" stood. A word that STE's dictionary does not approve goes even where a colleague would say it, as "begin" becomes "start". A writer needs STE's own PDF at hand, because its licence keeps the dictionary out of vtium's tree, so the dictionary rule stays with review. Each card moves the snapshots of its crate, and the last bless moves most of vtium-config's screen goldens. The 20-word limit for an instruction, the voice, the noun clusters and the "-ing" forms stay with review, because a tool cannot check them without false alarms.
- **One-way?** No. This record governs wording only, and a later rewording is the same kind of edit. The cost is the rewording itself, about 1,900 words.rs items and three tables, and the snapshot and golden moves it brings.
- **Probes:**
  - *Not confident (the dictionary):* Besides vtium's own names, every word on screen is a word STE's dictionary approves, in the one meaning it approves, so "start" and not "begin", and "check" only as a noun (D2). Answer in a word: dictionary, or plain words. For: the dictionary is half of STE and what makes one word mean one thing, and without it the soft edge grows a third allowance on the first card. Against: a writer looks each word up in STE's PDF, and some idiomatic words go. Lean: dictionary.
  - *Confident (the help's longer text):* The command table's details, the paragraph about each command that the help, the cards and the man page show, are on-screen words under this record, so each sentence there keeps to 25 words (D1). Answer in a word: yes, or no. For: a person reads them on screen in `vtium-config help` and on a card. Against: they are paragraphs, closer to a page than to a screen line, and the man page is a page. Lean: yes.
- **Inversion:** The decision sits between two ends. At one end, on-screen words follow docs/AGENTS.md's Writing rules, which a writer applies by ear, and the four rejected screens were written under them. At the other end, STE holds every string, labels included, so every key hint and column heading gains articles and verbs. vtium writes each sentence in STE and lets a label and vtium's names stand as STE itself lets them.

## Context

On 2026-12-15 the maintainer reviewed four of vtium-config's screens on the picture sheet and marked all four not approved for their wording. The layouts and the intent were correct (`basis`). The Save review screen says "The vtium on each VT does not read this folder, so nothing restarts.", which puts an article before a name and leaves its point to the end of the sentence. Its heading "Fonts it activates or deactivates" uses "it" for a noun the screen never states. The Flow tab says "policy open: a keyboard no rule names types into the active terminal". There a relative clause has lost its "that", and the keyboard is said to type. The maintainer named ASD-STE100 as the hint for each fix.

ASD-STE100 Simplified Technical English is a controlled form of English that the aerospace industry built for maintenance manuals, and that other industries now use for technical text. It has two parts: writing rules for grammar and style, and a dictionary of approved words, each in general with one meaning and one part of speech. A writer may also use the technical nouns and technical verbs of the subject field. The ninth issue, of January 2025, is the current one, and ASD gives it away free. This record could read ASD's own pages about the standard, but not the standard itself (`basis`). So the record states which facts come from ASD and which from secondary accounts.

Today two sets of rules govern on-screen words. crates/AGENTS.md's "Strings on screen" sets nine, such as the topic first, the reader's words and keys in brackets, and its rule 6 sends a writer on to docs/AGENTS.md's Writing rules. Those rules are written for pages and comments, and a writer applies them by ear. `make strings-check` checks where a text lives and its form, and a list of forbidden words, but nothing about how a sentence reads (`basis`). The maintainer chose to cover every word vtium shows a person, with vtium-config's crates reworded first. The maintainer also asked for a "soft edge" on some wording, and named the risk that a soft edge lets the scope creep (`basis`).

## Decision

### D1: which words

- **Every word vtium shows a person.** The rule covers the strings on screen that ADR-1514 D3 defines: vtium-config's screens, its command output and errors, check-config's messages, the console's notices, its on-screen display and panic screen, and warn and error log lines. Those strings live in the words.rs files.
- **The tables' text.** It also covers the text columns of the tables whose rows the help, the cards and the man page show: `means` and `label` in ADR-1403's key table, `summary`, `detail` and `arg-means` in ADR-1407's command table, and `means` in its option table. It covers each key's description in vtium-settings' `keys.rs`, which the Settings tab shows. An `example` column holds a command, which is not words.
- **Not words.** A name, a key, a value, a path, a command and an escape sequence enter a text as they are, as ADR-1514 D3 says. Info, debug and trace lines, panic messages and tests stay out, as there.

### D2: STE, the ninth issue

- **The writing rules and the dictionary.** On-screen words follow STE's writing rules and use the words its dictionary approves, each in the meaning and part of speech it approves. Where the dictionary approves a synonym, the writer uses that word, as "start" for "begin". STE's rule for technical verbs applies as STE writes it, because it is part of STE and not an allowance.
- **The ninth issue by name.** The rule names the ninth issue, of January 2025. A later issue is adopted by an edit to this record, because a new issue can change a rule or a dictionary entry.
- **The dictionary stays outside the tree.** STE's licence (CC BY-NC-ND 4.0, and ASD's copyright) keeps a copy of its dictionary out of vtium's tree. A writer reads the dictionary in ASD's PDF.
- **Articles in a sentence.** STE asks a writer not to leave out words, articles included, to shorten a sentence, as secondary accounts give the rule. So "the" stays where a sentence needs it. A name takes no article, so "vtium", not "the vtium". A sentence that opens with who acts, such as "vtium" or "Save", also does not open with "the". The maintainer's objection to a "the" at the start of each sentence is met that way.

### D3: the soft edge, two allowances

The soft edge is a closed list of exactly two allowances, and both come from STE's own scope.

1. **A label is not a sentence.** ASD describes STE's writing rules as rules for grammar, sentence structure and style, and this record reads them as rules for sentences. A label, a menu's or a tab's name, a key hint such as `[a] Add path`, a field name such as `Font set`, a column heading, and a label before a value, such as `More errors: 3`, are not sentences. They may stay terse, and an article or a verb may drop there. A label still uses dictionary words or vtium's names. When a text holds a label and then a sentence, as "policy open: …" does, the part after the label is a sentence and follows D4.
2. **vtium's names are technical nouns.** vtium's names of things are STE technical nouns and need not be in STE's dictionary. Examples are font set, look, head, frit where a file or a command names it, VT, vtlook, batch.conf, Save, Live trial, and each configuration key, command and file name. ASD's page on the ninth issue says that it introduced the designations technical nouns and technical verbs. Every other word is a dictionary word in its one meaning (D2).

Anything outside these two allowances is a change to this record, not a call in a card. A card that finds a text it cannot write under D2 to D4 reports the text to the steering session, and the steering session brings it to the maintainer as a proposed edit to this record. The maintainer named scope creep as the risk of a soft edge, so the list stays closed until the maintainer opens it.

### D4: the hard rules inside a sentence

Seven rules hold in every sentence on screen. They are the STE rules, and two rules of vtium's own, that the four rejected screens broke. The rest of STE's writing rules apply too, as STE writes them.

| Rule | Where it comes from |
|---|---|
| One statement per sentence: one instruction, or one fact. | STE's one instruction per sentence in a procedure, and one topic per sentence in a description. |
| At most 20 words in an instruction, and at most 25 in a description. A `{name}` placeholder and a key in brackets count as one word each. | STE's limits for procedural and descriptive sentences, as secondary accounts give them. The way the placeholders count is vtium's. |
| The active voice, and the imperative for an instruction: "Press [Ctrl+S] to save.", not "The draft can be saved with [Ctrl+S]." | STE: the imperative and the active voice in a procedure, the active voice in a description, and the passive only where the agent is unknown. |
| An "it" or a "this" refers only to a noun in the same text, and only where no other noun could be meant. A sentence never opens with "It". "This" opens a sentence only before its noun, as in "This terminal". | vtium's own, from the maintainer's words on the Save review screen. A screen line is read alone, so its pronoun's noun must be on that line. |
| No noun cluster of more than three words. A vtium name counts as one word. | STE's limit on noun clusters, as secondary accounts give it. |
| No "-ing" form of a verb, except a word that the dictionary approves, such as "during", or one inside a vtium name. | STE: "-ing" forms are usually not permitted. |
| The fact first, then the reason or the result. Write "Save restarts no console. vtium does not read this folder.", not "vtium does not read this folder, so nothing restarts." A condition that the reader needs before acting still comes first. | STE: a condition the reader must know comes first, and a description gives its main point first. crates/AGENTS.md's rule 1, the topic first. |

Two rewordings show the rules at work. The Flow tab's line becomes "policy open: if no rule names a keyboard, vtium sends that keyboard's keys to the active terminal." There the condition comes first and vtium acts. The Save review's line becomes the two sentences of the last row of the table. The card that rewords each screen writes its final text, and the maintainer judges it (D6).

### D5: what the check holds, and what review holds

A check is added only when every text it fails breaks a rule. A check that would fail correct text, so that a correct text needs a marker comment to pass, is not added. A slice of the build adds two rules to `make strings-check`, which already reads every words.rs item:

- **A long sentence.** The check splits each text into sentences at a ".", "!" or "?" followed by a blank or the end. It fails on a sentence of more than 25 words, and counts a placeholder as one word. A tool cannot tell an instruction from a description without false alarms. So the check holds every sentence to 25 words, which every instruction over 25 words breaks as well, and review holds instructions to 20.
- **An opening "It" or "This".** The check fails on a sentence whose first word is "It". It fails on one that opens with "This" or "That" directly before a verb from a short list the check keeps, such as "is", "means", "makes", "lets" and "can". So "This terminal is not a vtium console." passes, as crates/AGENTS.md's rule 5 needs.
- **The tables.** The same slice reads the text columns that D1 names, in the three tables and in vtium-settings' key descriptions once vtium-settings is covered. Each failure names the table, the row's id and the column.
- **Words with no approved meaning.** A word that STE's dictionary does not approve in any meaning, such as "begin", becomes a row of `tools/strings/forbidden.tsv` when a card removes it from vtium's text. The row's source names ASD-STE100. vtium writes each row itself as the rewording finds the word, and never copies the dictionary's list. A word that the dictionary approves in one part of speech only, such as "check", stays with review, because a whole-word match would fail its approved use.

Review holds the rest: one statement per sentence, 20 words in an instruction, the voice, a pronoun's noun inside a sentence, the noun clusters, the "-ing" forms, the fact first, the dictionary, and whether a text is a label. The author reads each text it changed against D2 to D4. The maintainer judges the screens on the picture sheet, as ADR-1505 sets for V3.

### D6: the build

ADR-1505's slices name what each slice proves.

1. **The four rejected screens.** One card rewords the texts of the four screens the maintainer rejected on 2026-12-15, wherever their words.rs items live. The maintainer judges the four on the picture sheet. Their approval is the first acceptance of the rewording, and it tests the rules on real screens before about 1,900 items move.
2. **The check.** One card on tools/strings adds D5's two sentence rules and reads the three tables' text columns. Each new rule fails on a planted text first. The sentence rules hold only the crates and tables that a card has reworded, so the gate stays green while the rewording runs. Each later card adds its crate to that list in the same change, as ADR-1514's crates.tsv grew. A text the rules fail is reworded, and never given a marker comment.
3. **vtium-config, one card for each crate.** One card for each crate rewords its words.rs items and writes its own snapshots again. The crates are vtium-config-core (about 730 items), vtium-config-tui (about 300), tab-flow (250), tab-looks (225), tab-fonts (125), tab-effects (125), vtium-config-macro (58), vtium-config (42), tab-settings (29), tab-help (21) and vtium-config-widgets (6). Two cards never reword the same crate at once.
4. **The three tables.** One card rewords the text columns of ADR-1403's key table and ADR-1407's command and option tables, and writes the compiled tables, the man pages and the help again.
5. **One bless of the shared screens.** vtium-config's screen goldens under crates/vtium-config/tests/screens/ show words from many crates. So they are written again once, after the crate cards and the tables land, and not by each card. The maintainer then judges the moved screens on the picture sheet.
6. **vtium's own crates, later.** A later card rewords the words.rs files of vtium's other crates, the console's included, and vtium-settings' key descriptions, as the maintainer chose.
7. **crates/AGENTS.md.** Rule 6 of "Strings on screen" sends a writer of on-screen words to this record and to docs/contributing/strings.md, in place of docs/AGENTS.md's Writing rules.

### D7: how this record relates to the other rules

- **docs/AGENTS.md's Writing rules** govern pages, comments, commits and records. This record governs the words vtium shows a person. Where the two differ for on-screen words, this record holds. For example, the Writing rules let "it" stand for a thing that the previous sentence named, and ask for sentences of varied shape. On screen, D4's pronoun rule and STE's uniform sentences hold.
- **crates/AGENTS.md's "Strings on screen"** keeps its rules, such as the topic first, the reader's words, things named in full, a key in brackets and one line for each message. Its forbidden words stay. This record adds how a sentence reads.
- **ADR-1514** keeps deciding where the words live and the check's other rules. This record adds what a words.rs text says and two rules to the check that ADR-1514 D5 built.
- **ADR-1402** translates vtium's text through gettext, with the English as the key. ASD says that controlled source text makes translation easier, because the words and the sentence forms vary less. No translation ships yet, so this rewording costs no translator any work. ADR-1402's count form, `More errors: 3`, is a label under D3's first allowance.

## Consequences

### Positive

- A writer and a reviewer judge a text against named rules, so a review finding names the rule that the text breaks.
- One word means one thing on every screen, and a sentence carries one fact, so a person reads a screen line once.
- The check fails on the two faults it can find without false alarms, a long sentence and an opening "It", and it also fails on them in the three tables.
- Translators of ADR-1402's catalogs get source text with fewer forms to translate.

### Negative

- The rewording touches about 1,900 items and three tables, and moves most of vtium-config's snapshots and screen goldens.
- A writer needs STE's PDF to check the dictionary, and the dictionary check stays a human one.
- Some on-screen text grows longer, because one sentence becomes two and a noun replaces a pronoun. That works against crates/AGENTS.md's rule of one line for each message at 80 columns, and a card resolves it by moving a fact behind a key, as that rule says.
- The rules rest in part on secondary accounts of STE until someone reads the ninth issue itself. A rule there that differs from this record's account is a correction to this record.

### Neutral

- vtium's docs keep their own Writing rules, so the help's longer text, which the man page shares with the screen, follows this record and reads plainer than the pages around it.
- The forbidden list grows with STE's unapproved words as the cards find them, each row written by vtium.

## Alternatives Considered

- **docs/AGENTS.md's Writing rules alone, applied with more care.** These are the rules the four rejected screens were written under. They suit a page that explains, and they ask a writer to judge by ear. The maintainer asked for STE because the result read poorly.
- **STE's writing rules without its dictionary.** Every word would be the common word in one meaning, judged by the writer, and no one would need the PDF. But that is a third allowance, and "one meaning" with no list to check it against drifts with each writer. This is the first probe.
- **STE for every string, labels included.** Each key hint, field name and column heading would gain articles and verbs, as in `[a] Add a path`, and cost columns on an 80-column screen. STE's writing rules govern sentences, so D3's first allowance keeps labels terse.
- **A commercial STE checker in the gates.** A checker would read every rule, dictionary included. But it would add a dependency and a licence to the gate line, and ASD endorses no checker and says that no tool replaces the standard.
- **A mechanical check of every rule,** with a part-of-speech tagger for voice, noun clusters and "-ing" forms. A tagger fails correct text, such as "is installed" read as a passive where it states a condition, and each such failure needs a marker comment. D5 adds a check only where every failure is a real fault.
- **A copy of STE's dictionary in the tree,** as an approved list the check reads. It would make the dictionary mechanical. But STE's licence forbids derivatives, and a list of about 900 words with their meanings and parts of speech is one.
