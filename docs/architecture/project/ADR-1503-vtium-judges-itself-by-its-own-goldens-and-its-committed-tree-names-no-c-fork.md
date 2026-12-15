---
contract: adr/v1
kind: decision
verb: change
capability: [process, harness]
basis:
  - operator: aaronsb
    level: directed
    said: "vtium is nearing the point where it stops treating the C fork as its first-class comparison. The work here may still use the fork internally, but the content committed to the GitHub repository does not refer to a C fork of kmscon, because such references confuse other readers."
    via: "the steering session, 2026-11-04"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The lists of differences from kmscon break the rule that agents write in the present tense, because 'differences from kmscon' will not mean the same thing six months from now. vtium makes a clean break in how it writes about itself as well."
    via: "the steering session, 2026-11-04, on the crate READMEs' lists of differences from kmscon"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The decision records stay as they are, since they are history. The only text in them to change is text written as if a reader could open the kmscon fork, because the maintainer plans to delete the fork."
    via: "the steering session, 2026-11-04, on the decision records"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "Code comments make the clean break and stop referring to old code libraries, which are only weight to carry."
    via: "the steering session, 2026-11-04, on code comments"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "An internal layer keeps the C fork's provenance available while vtium goes on being built privately, and nothing committed refers to it."
    via: "the steering session, 2026-11-04, on AGENTS.md"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "vtium judges itself by its own goldens from now on. The contribution guidance defines the judge before the builder."
    via: "the steering session, 2026-11-04, on the goldens and the tools"
    paraphrase: true
  - evidence: "measured 2026-11-04 on integration at 4667b6c2: `git grep -nE 'C reference|kmscon|libtsm'` finds 3,915 lines in 349 files. By area, in lines and files: tools/tier3 728 in 53; Rust source under crates/ 707 in 167, of which 575 are comment lines; tools/conformance 666 in 30; the decision records under docs/architecture/ 654 in 26 (594 in the 22 records, 111 of them in frontmatter and 483 in the bodies, and 54 in ADR-1000's two tables); the ten crate READMEs at the top of each crate 418; the docs pages 365 in 18, of which docs/c-reference.md holds 247; tools/tier2 153 in 17; other files under crates/ (the test READMEs, Cargo.toml comments, install/ files) 90 in 14; the other tools 90 in 8; AGENTS.md 17; the Makefile 15; COPYING 6; README.md 3; CONTRIBUTING.md 2; zensical.toml 1; .github/ none."
  - evidence: "measured 2026-11-04 on integration at 4667b6c2: ten crate READMEs carry a `## Departures` section, 246 bold-titled items in all (vtium-term 67, vtium 65, vtium-platform 42, vtium-image 20, vtium-render 15, vtium-config 13, vtium-font 10, vtium-parse 9, vtium-image-helper 3, vtium-settings 2); three carry `## C behaviour kept`, three `## Beyond the C reference`, the vtium crate's README a `## C notes` section, and vtium-term's README a `## Golden differences` section; docs/architecture.md has a `## Beyond the C reference` section and docs/vt-review.md a `## Departures from the C reference's review`. Thirteen of the 22 decision records carry a `C notes` section, and ten a section headed exactly `## Where vtium departs from the C reference` (fifteen carry a heading about departures of some form). A search of the record bodies for the C reference named with a present-tense verb finds 14 lines; the lines that point at the forks' checkouts are all in frontmatter basis entries."
  - evidence: "measured 2026-11-04 on integration at 4667b6c2: the goldens copied from the C reference are tier 1's corpus goldens (tools/conformance/corpus/golden, 164 files, and golden-frame) with the capability probes, tier 2's two PPMs in tools/tier2/reference/goldens/, and tier 3's 223 files in tools/tier3/c-goldens/ across seven variants. vtium's own goldens are tools/conformance/expected/ (49 screen files and the frame view), tools/tier2/goldens/ (86 files) and tools/tier3/goldens/ (158 files). The lists that excuse a difference from a copied golden are tools/conformance/expected.tsv (57 rows, every one of kind departure), tools/tier2/departures.tsv (4 rows) and tools/tier3/departures.tsv (10 rows covering 31 variant and screen pairs). tools/tier2/c-goldens.list names the 36 goldens of the C reference's tier 2, and tools/tier2/pending.tsv the 34 that no screen draws yet. Three C programs sit in the tree as the record of how digests and screens were made: crates/vtium-font/tests/reference/refdigest.c, crates/vtium-render/tests/reference/refcells.c and tools/tier2/reference/test_pixels.c; tools/tier2/src/cref.rs reads test_pixels.c on every tier 2 run to check that each ported screen carries its bytes."
  - evidence: "measured 2026-11-04 on integration at 4667b6c2: three make targets read the fork checkouts, `conformance-provenance`, `tier2-provenance` and `tier3-provenance`, through the variables LIBTSM and KMSCON, which default to the fork checkouts beside the vtium checkout; they run the subcommands `conformance provenance`, `tier2 provenance` and `t3.py provenance`, and tools/conformance/src/bin/conformance.rs and tools/tier2/src/bin/tier2.rs carry the same defaults. No gate and no CI job runs them. `make conformance` and `make tier2` check the copies inside the tree against their rows of provenance.tsv before they judge anything. tier 3's guest has twelve configuration files named guest/kmscon*.conf; its provisioning (guest/user-data.in) installs the C reference's runtime dependencies and links autovt@.service to kmsconvt@.service; its benchmark figures are named kmscon_cpu_ms, kmscon_cpu_pct, kmscon_cpu_ms_per_mpv_frame and kmscon_cpu_ms_per_tmux_sixel; and adr.yaml excludes tools/tier3/guest/screens/ from `adr cite` because the screens cite the C reference's own records."
  - evidence: "measured 2026-11-04 on integration at 4667b6c2, the mentions that name the released `kmscon` program or that the licence needs: COPYING and LICENSE carry kmscon's and libtsm's copyright notices and author lists; crates/vtium-font/src/unifont.rs, crates/vtium-parse/src/parser.rs and crates/vtium-parse/src/utf8.rs carry the copyright notices of the files they were ported from; docs/install.md's sections `Moving from kmscon` and `Sharing VTs with kmscon` tell a user how to move VTs from an installed `kmscon` to vtium and how to keep both; `vtium console` refuses `enable --all` while the template link names kmsconvt@.service; when the `term` key names `kmscon`, vtium answers XTGETTCAP from crates/vtium/install/kmscon.ti, which `make install-tree` installs; docs/why-vtium.md says vtium reads `kmscon`'s configuration file, but vtium never reads /etc/kmscon (crates/vtium/src/config/mod.rs, ADR-1500 D4): it reads a `kmscon` configuration file only when a user copies it to /etc/vtium/vtium.conf."
  - upstream: "Claude Code's memory documentation (code.claude.com/docs/en/memory), read 2026-11-04: Claude Code loads CLAUDE.md and CLAUDE.local.md from the working directory and every directory above it; a gitignored CLAUDE.local.md exists only in the worktree where it was created; by default Claude Code reads AGENTS.md only when no CLAUDE.md, .claude/CLAUDE.md or CLAUDE.local.md is in the working directory or above it, and a CLAUDE.md that imports AGENTS.md brings AGENTS.md in through the import."
  - standard: "The MIT licence that vtium, kmscon and libtsm are under: the copyright notice and the permission notice shall be included in all copies or substantial portions of the software."
  - evidence: "measured 2026-11-04 on integration at 4667b6c2, what the three provenance records cover: tools/conformance/provenance.tsv lists the corpus' cases, its 164 goldens in each of golden/ and golden-frame/, corpus/INTERFACE.md, corpus/cases.list, probes/probes.replay, crates/vtium-term/tests/palettes.c.txt and six generator inputs; tools/tier2/provenance.tsv lists tools/tier2/reference/test_pixels.c and the two PPMs beside it; tools/tier3/provenance.tsv lists the 223 files of c-goldens/, guest/kmscon-minimal.conf and guest/kmscon-minimal-psf.conf, guest/meta-data, guest/user-data.in, guest/tier3-install and its service, 29 screen scripts, kitty-common.inc, sixel-common.inc and tmux-grid.inc, mpv-stats.lua, the photo directory and t3img.py. `make conformance`, `make tier2` and tier 3's preflight refuse to run when a listed copy differs from its row. The tracked screens mpv-sixel.sh and tmux-grid.inc read the benchmark names kmscon_pid and kmscon_ms that acceptance.inc, which no provenance record lists, defines."
  - evidence: "read 2026-11-04 on integration at 4667b6c2: vtium's default TERM is `xterm-vtium` (crates/vtium-settings/src/keys.rs, TERM_NAME), its own terminfo entry in crates/vtium/install/xterm-vtium.ti, named with the xterm- prefix so that a program which guesses a terminal's abilities from its name treats it as xterm-like; the `term` key sets TERM, and its comment in crates/vtium/install/vtium.conf.example says the default names vtium's own entry and XTGETTCAP answers from it, that `kmscon` names the C reference's entry and XTGETTCAP answers from that, and that under any other name XTGETTCAP knows no capability."
  - standard: "console_codes(4), Linux man-pages 6.19 (man7.org, read 2026-11-04): the control characters, escape sequences and character-set mappings the Linux console supports, a subset of VT102 and ECMA-48 with private sequences of its own, compared there with the VT102 and xterm."
  - precedent: ADR-1501
  - precedent: ADR-1000
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "The private layer is deferred, because it is not yet clear that it works as intended. AGENTS.md and CLAUDE.md stay as they are for now, and the maintainer revisits them once the open issues have clearly fallen and vtium is more stable."
    via: the steering session, 2026-11-04
    paraphrase: true
  - operator: aaronsb
    said: "let's adjust 'moving from kmscon' to 'moving from another DRM/KMS VT'."
    via: the steering session, 2026-11-04
  - operator: aaronsb
    said: "Outward sweep now"
    via: the steering session, 2026-11-04; the maintainer chose this option from the steering session's interview, and the option's label and its description (the docs, README, crate READMEs, code comments, renames and the fork-refs check now; AGENTS.md, CLAUDE.md, the provenance records, the C programs and docs/c-reference.md as they are until the revisit) are the steering session's wording
  - operator: aaronsb
    said: "The excused cases' goldens are replaced with vtium's own output in one review pass, as vtium bootstraps its own goldens. The other copied goldens pass today, and they become vtium's goldens as they stand."
    via: the steering session, 2026-11-04
    paraphrase: true
    covers: [the judge]
  - operator: aaronsb
    said: "Should ADR-1000 drop its c_reference column and take fbcon as a comparison target in its place?"
    via: the steering session, 2026-11-04, on ADR-1000's c_reference column; a question, which the steering session answers with the lean this record drafts, pending the maintainer's confirmation
    paraphrase: true
  - operator: aaronsb
    said: "Delete these files now, because left in the tree they would keep pulling agents' reasoning toward the fork. The maintainer watches how the work goes afterward."
    via: the steering session, 2026-11-04, on the provenance records, the C test programs, c-goldens.list and cref.rs, the provenance make targets and docs/c-reference.md
    paraphrase: true
  - operator: aaronsb
    said: "Keep kmscon as a terminal name a user can choose, because programs know the released kmscon, although a program that uses that name sees fewer of vtium's abilities than vtium has. The maintainer asked whether vtium's own terminfo entry, once installed, serves programs as well as any other terminal's entry, or whether some programs know only a fixed list of popular terminals."
    via: the steering session, 2026-11-04, on the kmscon terminal name
    paraphrase: true
  - operator: aaronsb
    said: "One history sentence"
    via: the steering session, 2026-11-04, on docs/why-vtium.md's Beside kmscon; the maintainer chose this option from the steering session's interview, and the option's label and its description (the section becomes one past-tense sentence saying vtium began from kmscon, and the comparison table keeps kmscon as one row among the others) are the steering session's wording
  - operator: aaronsb
    said: "Yes, Linux console column"
    via: the steering session, 2026-11-04, on ADR-1000's c_reference column; the maintainer chose this option from the steering session's interview, and the option's label and its description (drop c_reference and add a linux column for the kernel's console) are the steering session's wording
    covers: [ADR-1000's comparison column]
  - operator: aaronsb
    said: "AGENTS.md takes the smallest edit, as the steering session leaned."
    via: the steering session, 2026-11-04, on AGENTS.md's references to deleted files and targets; the lean the maintainer accepted is the steering session's wording
    paraphrase: true
  - operator: aaronsb
    said: "Let's not gate for something we are dropping - comparison to the c fork"
    via: the steering session, 2026-11-06, on whether fork-refs joins the gate line
  - operator: aaronsb
    said: "when I mean rebaseline I mean - fix all the problems firs then baseline agsint ourselves and no longer the c fork"
    via: the maintainer's message to the steering session, 2026-11-06, after choosing to re-baseline tier 3's seven text screens
  - operator: aaronsb
    said: "I think that we probably should pick some more fonts that we can use that support these languages better. There's no specific reason to stick to dejavu; we could pick a 'well known' font for these other languages, that is open source/available. We hve to remember we're evaluating the ability of the terminal to represent the characters and glyphs, not the quality of the font or it's coverage."
    via: the maintainer's own answer in the steering session's question tool, 2026-11-06, to the question of how tier 3 draws Chinese and Japanese characters
  - operator: aaronsb
    said: "Noto Sans CJK"
    via: the steering session's question tool, 2026-11-06, on how tier 3's seven text screens and tier 2's owed screens leave the C reference's pictures; the option wording is the steering session's
  - operator: aaronsb
    said: "Keep vtium's dashes"
    via: the steering session's question tool, 2026-11-06, on how tier 3's seven text screens and tier 2's owed screens leave the C reference's pictures; the option wording is the steering session's
  - operator: aaronsb
    said: "Tier 2's fonts: download pinned, cached"
    via: the steering session's question tool, 2026-11-06, on how tier 3's seven text screens and tier 2's owed screens leave the C reference's pictures; the option wording is the steering session's
  - operator: aaronsb
    said: "All 34 tier 2 screens before alpha.6"
    via: the steering session's question tool, 2026-11-06, on how tier 3's seven text screens and tier 2's owed screens leave the C reference's pictures; the option wording is the steering session's
  - operator: aaronsb
    said: "Delete the C reference's GL goldens and relabel the minimal variants' goldens as vtium's"
    via: the steering session's question tool, 2026-11-06, on how tier 3's seven text screens and tier 2's owed screens leave the C reference's pictures; the option wording is the steering session's
  - operator: aaronsb
    said: "Accept vtium's size"
    via: the steering session's question tool, 2026-11-06, on whether a color emoji scaled to fill its two cells is an accepted difference in tier 3's emoji screen; the option wording is the steering session's
  - operator: aaronsb
    said: "let's also make sure our features tsv is consistent with github, and that we're not relating to kmscon other than as an external reference now"
    via: the steering session, 2026-11-07
  - operator: aaronsb
    said: "Policy + live text (Recommended)"
    via: "the steering session's question tool, 2026-11-07, on what not relating to kmscon other than as an external reference changes; the maintainer chose this option, and its label and its text are the steering session's wording. The option's text read: \"kmscon becomes a reference like xterm or foot. AGENTS.md and the two ways drop the 'design from the C reference' rule. vtium's own specs and goldens judge vtium, and the copied goldens keep a provenance note. Reader pages and code comments stop calling it 'the C reference' and mention kmscon only where a user moves from it. ADR bodies stay as history, and a new ADR amendment records the change.\""
  - operator: aaronsb
    said: "1. yes"
    via: "the steering session, 2026-11-07, answering whether fork-refs becomes a gate, after text written for alpha.6 named the C reference in 8 places. The question read: \"Make `fork-refs` a gate? It runs only on demand, by your choice recorded in ADR-1503 D8. Within two days, text written for alpha.6 brought \"the C reference\" back in 8 places. I lean towards adding it to `make gates` and CI.\""
  - operator: aaronsb
    said: "2. yes"
    via: "the steering session, 2026-11-07, answering whether open question 1 closes. The question read: \"No private directory for fork rules: with kmscon as an external reference, no such rules remain, so the agent is closing open question 1 as unneeded.\""
  - operator: aaronsb
    said: "let's actually just re-write the 'nobody working on vtium writes to kmscon/kmscon and instead use the phrasing 'we only work on vtium repositories' or something to that effect. basically, anywhere there's guidance about kmscon, we remove that guidance and replace it with something redirecting logically to interact with vtium"
    via: the steering session, 2026-11-07, on AGENTS.md's rule about kmscon's repositories
  - operator: aaronsb
    said: "vtium's goldens fall into two tiers that are reviewed differently. The maintainer reviews every new or moved pixel golden of tier 2, tier 3 and the specimens by eye, at natural 1:1 resolution, because people judge the shape and flow of a drawing best. A behaviour golden of tier 1 is a readable case that cites the specification statement it tests in a # spec: line, with an expected result written independently of vtium before vtium's output is seen, from the specification or from an outside reference. Where that expectation agrees with vtium's output, a fresh reviewer agent checks that each cited statement supports it, and the steering session accepts the golden in a golden-only commit; the maintainer does not review these one by one. Where the two disagree, the case comes to the maintainer as a short question. An opaque .bin case converts to a readable case where its input stays byte-identical, and a .bin case that stays keeps the maintainer's review. At intervals the maintainer reviews the behaviour tier as a whole, to catch drift that case-by-case agreement cannot see. The author of a change never accepts its own golden, in either tier."
    via: the steering session's question on 2026-11-13, on reviewing tier 1 goldens
    paraphrase: true
    covers: [the behaviour tier's review]
  - operator: aaronsb
    said: "The behaviour tier's review is a ladder of three steps, and it applies to every failing comparison, not only to new goldens. First, the tool compares vtium's output with the golden, or a new case's output with its independent expectation; a match needs no one. Second, a fresh reviewer agent gets every mismatch, a regression where an accepted golden now fails or a new case whose expectation and output differ. It reads the cited specification statement and the maintainer's recorded decisions and settles the obvious cases: vtium is wrong, a defect to fix while the golden stays, or the golden or expectation is wrong, a golden-only change that names the statement that settles it. A case is obvious when a specification statement or a recorded decision addresses it directly and leaves one reading. Third, the maintainer gets what the reviewer cannot settle: more than one defensible reading, no statement that addresses the case, or a reading that would change a recorded decision, each as a short question with the quote, the readings and the one vtium follows. The author of a change never acts as the second step's reviewer of its own change. For pixel goldens an agent may triage a moved picture, such as which change moved it and by how many pixels, but acceptance stays with the maintainer at 1:1."
    via: the steering session, 2026-11-13, adding to the decision on reviewing tier 1 goldens
    paraphrase: true
    covers: [the behaviour tier's review]
  - operator: aaronsb
    said: "The drift review's cadence is accepted as proposed: once per release candidate, in V3, over the behaviour goldens accepted or changed without the maintainer since the previous release's tag. The independent expectation is kept as the lean said: the author commits it as the case's provisional golden, with the case on the provisional list, before running vtium on it, so a disagreement shows as a diff in the next golden-only commit. The maintainer's answers to step 3 questions are kept in the record that governs the area, through adr consider. A new case that matches its expectation still gets the fresh reviewer's citation check. While a step 3 question is open, a new case stays provisional and a change that makes an accepted golden fail does not merge; provisional cases waiting for the maintainer may accumulate between reviews, and the maintainer accepts that."
    via: the steering session's question on 2026-11-13, on the two-tier review amendment
    paraphrase: true
    covers: [the behaviour tier's review]
  - operator: aaronsb
    said: "vtium's baseline generators and comparators combine into one test repository of visual tests. … The existing ADRs are amended first, in the standard terms, so that they state the new structure as vtium's current decision. The tests then change in one pass to match them. … vtium uses standard testing terms throughout, in place of the casual words it used before [a table maps each: bare test, card to fixture; golden to baseline (golden master), approved and received in approval testing; provisional to unapproved baseline; sheet to test case; the questionnaire to verification steps, from the acceptance criteria; yes / no / unsure, notes to test result (pass, fail, blocked), tester's notes; page to run view; sheet shown alone to isolated test case; sheet that drives vtium-config to semi-automated test; display sizes, CPU and GPU to test configurations, the test matrix; TSV rows, ADRs to requirements, traceability, the traceability matrix; test with no reference to orphan test, and a requirement with none to a coverage gap; the store to test repository; comparing with the golden to oracle, image comparison with a tolerance; merging duplicates to test suite consolidation]. The tiers: tier 1 is a state snapshot test with no drawing, tier 2 a visual regression test through vtium's renderer, tier 3 an end-to-end system test of the installed binary on DRM, and the VT review user acceptance testing. A test case is 40 columns wide and up to 25 rows tall. A small console shows one, and an 80-column console shows two. A state baseline is written from the specification wherever one exists. Where a test case verifies a vtium decision, such as a sprite's shape, the image baseline carries it. Every test case runs in every configuration by default, and narrows the list only with a stated reason. Tier 3 compares with tier 2's image baseline in the same configuration, within the tolerance vtium already declares. vtium-config's text screens join the repository after the image tests. Each test case traces to a requirement: a row of a requirement table or a numbered ADR decision. A check fails an orphan test. It starts as a report and becomes a gate once every existing test case is linked. agent-ways gains a testing way that asks for the link. alpha.15 ships with tier 3's baselines still unapproved."
    via: the maintainer's decisions of 2026-12-09, written in vtium's issue on one store of visual tests, answering the questions of the design page "One store of visual tests", draft 2; the bracketed list summarizes the issue's table of terms
  - operator: aaronsb
    said: "556 is good - I've read it [the amendments of the testing records into standard terms, with the three mappings as proposed: baseline commit, skipped, and the picture sheet kept as the approval page]"
    via: the maintainer's message to the steering session, 2026-12-10, after reading the pull request that amends the testing records
observable:
  - "`docs/scripts/fork-refs` exits 0 on the tree after the sweep, and exits 1 naming the file and line when a planted line in a crate README says `the C reference`"
  - "Every case is judged by one golden in one directory per tier: tools/conformance/expected.tsv, tools/tier2/departures.tsv, tools/tier3/departures.tsv and tools/tier3/c-goldens/ are gone, and `make conformance`, `make tier2` and `make tier3` pass"
  - "`git ls-files` lists no provenance.tsv under tools/conformance, tools/tier2 or tools/tier3, no .c file, and no docs/c-reference.md, and `make help` lists no target with provenance in its name"
  - "No crate README has a section named Departures, C behaviour kept, Beyond the C reference or C notes"
  - Every `.scenario` under tools/conformance/scenarios/ and every `.case` under tools/conformance/vtium/cases/ has a `# spec:` line
status: accepted
date: 2026-11-04
deciders:
  - aaronsb
related:
  - ADR-1000
  - ADR-1501
  - ADR-1502
  - ADR-1504
  - ADR-1505
---


# ADR-1503: vtium judges itself by its own goldens and its committed tree names no C fork

## Summary

> Edited 2026-11-07: the revisit happened (D6), and the Decided line's sentence about AGENTS.md and CLAUDE.md says what they say now. The earlier sentence kept them as they were until the revisit, apart from the smallest edit that removed AGENTS.md's references to deleted files and targets; git keeps that text.

> Edited 2026-11-13: goldens are reviewed in two tiers (D10). The Decided line gained its last five sentences, the Trades away line its last two sentences, and the Probes their second *Not confident* probe.

> Edited 2026-12-10: vtium's visual tests move into one test repository, named in standard testing terms (D11). The Decided line gained its last five sentences.

- **Decided:** vtium's own goldens are the judge of every tier. Every golden copied from the C reference, the maintainer's forks of `kmscon` and `libtsm`, becomes vtium's golden under the same review rule as every other golden, and each case has one golden in one directory per tier: the cases that pass today only because a list excuses their difference, about 85, get vtium's own output as their golden in golden commits batched by tier for one review pass, and the excuse lists go. The behaviour vtium implements is defined by the specifications it cites, ADR-1000's tables and its goldens, so the crate READMEs' departure lists go and a choice a reader needs is stated in the present tense as what vtium does and why. ADR-1000 drops its `c_reference` column and gains a `linux` column for the Linux kernel's own console. The leftovers of the fork are deleted now, and git keeps them: the three provenance records and the checks that read them, the three C test programs, tier 2's list of copied goldens and the code that checks screens against a C file, the three provenance make targets, and docs/c-reference.md. The docs, the README, the crate READMEs, code comments and strings, CONTRIBUTING.md, the Makefile and the tools are swept now, and a new check, `docs/scripts/fork-refs`, keeps the committed tree from naming the fork again. AGENTS.md gives no guidance about `kmscon`: it says that other terminals are external references and that work on vtium happens only in vtium's own repositories, and it no longer tells agents to design from the C reference; CLAUDE.md only imports AGENTS.md (D6). The README keeps a short history in the past tense, the licence files and ported files keep their copyright notices, and text about the released `kmscon` program stays, including `kmscon` as a terminal name a user can choose. Existing decision records stay as history, with a pass over sentences that read as if the forks can be opened. Goldens are reviewed in two tiers (D10). The maintainer reviews each pixel golden by eye. A behaviour golden is judged on a ladder of three steps: the tool's comparison, a fresh reviewer, and the maintainer. The reviewer settles each mismatch that a specification statement or a recorded decision settles with one reading, and the maintainer answers the rest. The maintainer also reviews the behaviour tier against drift at intervals. vtium's visual tests live in one test repository, named in standard testing terms, and every tier runs its test cases (D11). Tier 1 is a state snapshot test and tier 2 a visual regression test. Tier 3 is an end-to-end system test that compares with tier 2's image baseline, and the VT review is user acceptance testing. A test case is 40 columns wide and up to 25 rows tall, and runs in every test configuration unless it states a reason. Each test case traces to a requirement, and a check reports an orphan test, then fails it once every test case is linked.
- **Trades away:** an outside judge. The copied goldens were drawn by a program vtium did not write; once they are vtium's, a regression the maintainer approves in a golden commit is no longer caught by anything independent. The departure lists' record of why each behaviour differs shrinks to the statements a reader still needs, and the rest lives in git history. The maintainer reviews three golden commits, one per tier, for about 85 cases (50 in tier 1, 4 in tier 2, 31 variant and screen pairs in tier 3). A contributor, and an agent, loses the map of how the C reference worked and the pointer from a comment to the C code it was written against; the maintainer chose that on purpose and watches how agents work without it. Under D10, the maintainer no longer reads each behaviour golden that agrees with its expectation, or each golden change a reviewer settles. A reading that both the case's author and its reviewer got wrong waits for the drift review.
- **One-way?** Expensive now, and one-way once the maintainer deletes the forks. Every committed change, the deleted files included, is in git and can be put back. Once the forks are gone, nobody can check a copied golden against its source again.
- **Probes:** *Confident (the judge):* where vtium deliberately draws or answers something other than a copied golden shows, the golden is replaced by vtium's output in a commit the maintainer reviews, and no list of departures stays beside it. *Not confident (ADR-1000's comparison column):* ADR-1000's tables lose their `c_reference` column, which recorded what the C reference did for each mode and feature, even though ADR-1000 is otherwise a record the maintainer called historical; the five columns for other terminals stay. *Not confident (the behaviour tier's review):* a fresh reviewer settles only the cases with one reading and sends the rest to the maintainer. The drift review catches what the reviewer gets wrong.
- **Inversion:** Between "keep naming the C reference as the judge until the forks are deleted" (the tree stays tied to code nobody outside can read) and "erase every trace of where vtium came from" (history, licence notices and the released `kmscon` user's path go too). The answer keeps the judge's values as vtium's own goldens, deletes the files that exist only to tie vtium to the fork, keeps the history in the README, the records and git, and leaves AGENTS.md's working rules for the steering session to the revisit.

## Context

vtium was built against the C reference: the maintainer's forks of the C terminal `kmscon` and its screen and parser library `libtsm`, frozen as the measure vtium had to meet. Its tests compared vtium with goldens, saved expected results, copied from the C reference with a record of where each came from (its provenance). A difference from a copied golden had to be a departure, a listed difference with its reason, and the crate READMEs list 246 of them. AGENTS.md tells every agent to answer each design question from the C reference's code first, and the code comments, docs and tools cite the C reference's files and functions on 3,915 lines in 349 files.

vtium now does more than the C reference did, and in places it draws better, so a copied golden can hold vtium back. The maintainer plans to delete the forks. A reader of the public repository cannot open them, and a list of "differences from kmscon" describes vtium by what another program did, which goes stale and breaks the rule that vtium is written about in the present tense. The maintainer also expects that files about the fork, left in the tree, keep pulling agents' reasoning toward it.

> Edited 2026-11-13: goldens are reviewed in two tiers (D10). The terms read: "A provisional golden is one of vtium's goldens that the maintainer has not reviewed yet, and it judges nothing. A golden commit is a commit that changes goldens' values and nothing else, lists each value that moved and why, and that the maintainer reviews."

> Note 2026-12-10: D11 gives these terms their standard names. A golden is a baseline, a provisional golden an unapproved baseline, and a golden commit a baseline commit. D11's table maps the other words of this record.

Terms used below. A golden is a saved expected result that a tier compares vtium's output with. A provisional golden is one of vtium's goldens that has not been accepted yet, and it judges nothing. A golden commit is a commit that changes goldens' values and nothing else, and lists each value that moved and why. D10 says who reviews a golden commit. An excuse list is a file that lets a case pass while vtium's output differs from its golden: tools/conformance/expected.tsv, tools/tier2/departures.tsv and tools/tier3/departures.tsv. The revisit is the later piece of work, once the open issues have come down and vtium is more stable, that decides what AGENTS.md and CLAUDE.md say about the forks and whether a private layer of uncommitted files holds that (D6).

## Decision

### D1: vtium's goldens are the judge

> Edited 2026-11-13: goldens are reviewed in two tiers (D10). The paragraph's last sentence read: "AGENTS.md's rule holds for all of them alike: the author of a change never rewrites the golden that judges it, and a golden changes only in a golden commit the maintainer reviews."

Every tier judges vtium by vtium's goldens. Every golden copied from the C reference becomes vtium's golden. AGENTS.md's rule holds for all of them alike: the author of a change never rewrites the golden that judges it, and a golden changes only in a golden commit. D10 says who reviews that commit, by the tier of review the golden belongs to.

Every case passes today, but not every case passes because vtium produces what its copied golden shows. About 85 cases pass only because an excuse list covers their difference: the 50 cases that the 57 rows of tools/conformance/expected.tsv cover, the 4 of tools/tier2/departures.tsv, and the 10 rows of tools/tier3/departures.tsv, which cover 31 variant and screen pairs. Calling those copied goldens vtium's as they stand would give vtium goldens that show output vtium does not produce. Each of these cases instead gets vtium's own output as its golden. The golden commits are batched one per tier, and each lists every case, what moved, and the specification or decision behind the difference, so the maintainer reviews all of them in one pass. Each tier's excuse list goes in the commit after that tier's golden commit.

Each tier keeps its goldens in one directory, one golden per case. tools/tier2/reference/goldens/*.ppm move into tools/tier2/goldens/ with no byte changed. tools/tier3/c-goldens/ merges into tools/tier3/goldens/: where goldens/ already holds vtium's golden for a case, the copy goes, and every other copy moves with no byte changed. A commit that only moves goldens, with no byte changed, is not a golden commit, and git shows it as a rename. tools/conformance/expected/ is different: its screen/ (49 files) and frame/ (50 files) hold vtium's output for tier 1's excused cases under the same names as the goldens in corpus/golden and corpus/golden-frame, so merging it into the corpus replaces those goldens' bytes. That merge is tier 1's golden commit, and it lists each case.

> Note 2026-12-14: the stores now use D11's words. Tier 2's baselines are in `tools/tier2/baselines/` and tier 3's in `tools/tier3/baselines/`. Tier 1's corpus keeps them in `baselines/`, `baselines-frame/` and `baselines-display/`, and vtium's own cases moved into the corpus from `tools/conformance/vtium/`. Each store's unapproved list is a file named `unapproved.tsv`, and tier 1 keeps one, `tools/conformance/unapproved.tsv`, for its cases and its scenarios.

Tier 1's golden commit also covers the capability probes. The copied `xtgettcap` probe in tools/conformance/probes/probes.replay gets vtium's expected answer, and the `departure` line in tools/conformance/probes/vtium.replay that let vtium's answer stand in for it goes, together with the code in tools/conformance that checks a probe's departure against a crate README.

With tools/conformance/expected.tsv gone, `conformance issues`, which `make conformance-issues` runs, reads capabilities.list alone. No row of expected.tsv is of the pending kind today; all 57 are departures. A copied case that vtium does not pass yet because an open issue owes the work is listed in tier 1's provisional list, which today holds vtium's own cases (tools/conformance/vtium/provisional.tsv) and covers the copied corpus from then on, so its golden judges nothing until the work lands; the capability the case needs is a `missing` line in capabilities.list that names the issue, and `conformance issues` checks that the issue is still open.

The provenance records go (D3), and with them the checks that compare each copy with its record before a run, in `make conformance`, `make tier2` and tier 3's preflight. vtium's goldens are guarded by the golden commit rule and by git, as vtium's other goldens are today. tier 2 stops checking its screens against the C program test_pixels.c: each screen's bytes live in tools/tier2/src/screens.rs as vtium's own, and tools/tier2/src/cref.rs goes. tools/tier2/pending.tsv becomes the list of screens tier 2 still owes, each named for what it shows. The glyph and cell digests in vtium-font's and vtium-render's tests are vtium's goldens; a deliberate change to what they cover writes the digest the failing test prints, in a golden commit.

Names in the tree that say "C", "reference" or "kmscon" for vtium's own files are renamed to say what they are now:

| Now | Becomes |
|---|---|
| tools/tier3/c-goldens/ | merged into tools/tier3/goldens/ |
| tools/conformance/expected/ | merged into tools/conformance/corpus/golden and golden-frame |
| tools/tier2/reference/goldens/*.ppm | tools/tier2/goldens/ |
| `c_goldens`, `c-goldens` and `kmscon_goldens` names in tools/tier2 and tools/tier3, and `c_ref` names in crates/vtium-render/tests/memory.rs | names for what the values are, such as `goldens` or `budget` |
| crates/vtium-font/tests/reference/ and crates/vtium-render/tests/reference/, with tests/reference.rs in each crate | tests/digests/ and tests/digests.rs |
| tier 3's twelve guest configurations, guest/kmscon*.conf | guest/vtium*.conf, as vtium.conf, vtium-gl.conf, vtium-minimal.conf |
| tier 3's benchmark names `kmscon_cpu_ms`, `kmscon_cpu_pct`, `kmscon_cpu_ms_per_mpv_frame` and `kmscon_cpu_ms_per_tmux_sixel`, and `kmscon_pid` and `kmscon_ms` in guest/screens/acceptance.inc and the screens that read them | `console_cpu_ms`, `console_cpu_pct`, `console_cpu_ms_per_mpv_frame`, `console_cpu_ms_per_tmux_sixel`, `console_pid`, `console_ms` |
| ADR-1000's `c_reference` column | removed, and a `linux` column added (D2) |

tier 3's guest provisioning stops installing the C reference's runtime dependencies and stops linking autovt@.service to kmsconvt@.service. That changes the base image's inputs, so each checkout builds a new base image once, and the commit that does it runs every tier 3 variant to show that no golden moved.

### D2: what defines vtium's behaviour

The behaviour vtium implements is defined by the specifications vtium cites, ADR-1000's tables, and vtium's goldens. No committed text defines vtium by comparison with another program.

The crate READMEs' `Departures`, `Golden differences`, `C behaviour kept`, `Beyond the C reference` and `C notes` sections go, as do docs/architecture.md's `Beyond the C reference` and docs/vt-review.md's `Departures from the C reference's review`. The excuse lists cite README entries, so the README sections go after the golden commits and the excuse lists (D1). The author of the sweep reads each item and does one of three things with it. An item that a specification and a test already say is dropped. An item a reader needs, such as a bound, a refusal, or a choice between two readings of a specification, becomes a present-tense statement in the crate README of what vtium does and why, with the specification it cites. An item that is about a mode or feature row becomes a sentence in that row's note column in ADR-1000. A security fix that the C reference lacked is stated as what vtium does, with the specification it follows.

ADR-1000's tables drop the `c_reference` column and gain a column named `linux` for the Linux kernel's own console: the escape and control sequence handling of the kernel's VT layer, which every Linux machine has, which fbcon draws, and which programs meet under TERM=linux. Like the columns for xterm, foot, Ghostty, WezTerm and kitty, it records published documentation: its values come from console_codes(4), in the words those columns use. This record does not fill the column. One edit to ADR-1000, a branch of its own in the sweep, drops `c_reference`, adds `linux` and fills it, with a dated note in ADR-1000 saying what changed and why. A row whose behaviour console_codes(4) leaves unclear reads `unverified`, and those rows go into a guide for the maintainer's VT review, because an agent on this machine never opens a /dev/tty<N> console and so cannot try the kernel console itself.

### D3: committed text describes vtium and cites no C code

Code comments, strings in code (such as the bounds table's citations in vtium-font and test failure messages), crate READMEs, docs pages, CONTRIBUTING.md, the Makefile, configuration file comments, tier 3's screen scripts and the tools describe vtium in the present tense and do not cite the C reference, its files, its functions or its issues. A comment that explained vtium's code by the C function it followed explains what vtium's code does, or goes.

The files that exist only to tie vtium to the fork are deleted, and git keeps them: tools/conformance/provenance.tsv, tools/tier2/provenance.tsv and tools/tier3/provenance.tsv; the C test programs tools/tier2/reference/test_pixels.c, crates/vtium-font/tests/reference/refdigest.c and crates/vtium-render/tests/reference/refcells.c; tools/tier2/c-goldens.list and tools/tier2/src/cref.rs; the make targets `conformance-provenance`, `tier2-provenance` and `tier3-provenance`, the LIBTSM and KMSCON variables and the `provenance` subcommands of conformance, tier2 and t3.py; and docs/c-reference.md with its entry in zensical.toml's menu. The READMEs beside the digests say how vtium's digests are checked and changed, without the recipe for the deleted C programs.

The files that came from the C reference and stay are vtium's own now, and the sweep rewrites their text like any other file: tools/conformance/corpus/INTERFACE.md, the replay interface's description, and tools/conformance/probes/probes.replay, whose comments cite the C reference and its issues. docs/modes.tsv is generated from vtium-term's mode table and carries `libtsm#N` citations in its spec column, so the branch that sweeps strings in code changes them in the table and regenerates docs/modes.tsv.

These stay, because they serve a reader who has no fork:

- The README's `Provenance` section keeps a short history in the past tense: vtium began as a Rust program derived from `kmscon` and `libtsm`, whose authors COPYING lists.
- COPYING and LICENSE keep kmscon's and libtsm's copyright notices and author lists, and a file ported from them keeps its notice (vtium-font's unifont.rs and vtium-parse's parser.rs and utf8.rs today), as the MIT licence requires. Their prose follows the tense rule.
- Text about the released `kmscon` program that a user may have installed: docs/install.md's `Sharing VTs with kmscon`, `vtium console`'s handling of kmsconvt@.service and the code and comments behind it, and vtium reading a `kmscon` configuration file that a user copies to /etc/vtium/vtium.conf; vtium never reads /etc/kmscon. Each describes another program on the user's machine in the present tense and says nothing about how vtium was judged.
- docs/install.md's `Moving from kmscon` becomes `Moving from another DRM/KMS VT`, rewritten to cover moving to vtium from any other terminal that runs on a VT through DRM/KMS, with `kmscon` as one example among others.
- docs/why-vtium.md's `Beside kmscon` becomes one past-tense sentence saying vtium began from `kmscon`, and the page's comparison table keeps `kmscon` as one row among the others. The section's claim that vtium reads `kmscon`'s configuration file goes with it, since vtium never reads /etc/kmscon.
- Text that a golden shows changes only in a golden commit. tier 3's screens print "kmscon" where the goldens show it: guest/screens/boxdraw.sh's heading, the three notices in guest/screens/kitty-files.sh and the heading of guest/screens/sixel-bound.sh. That text changes with tier 3's golden commit, so the maintainer reviews tier 3 once.

### D4: the terminal names

vtium's default TERM is `xterm-vtium`, its own terminfo entry, which describes everything vtium does. A program that reads terminfo, as most programs on Linux do through ncurses, learns vtium's abilities from that entry exactly as it would from any other terminal's entry; there is nothing special about the entries that ship with ncurses beyond being installed everywhere. The entry's name starts with `xterm-` so that a program that guesses a terminal's abilities from its name, instead of reading terminfo, treats vtium as xterm-like. vtium also answers XTGETTCAP, the query by which a program asks the terminal itself for a capability, from the same entry.

`kmscon` stays as a name a user can choose with the `term` key, for a machine or a program that knows the released `kmscon` and not vtium. Under it, vtium answers XTGETTCAP from crates/vtium/install/kmscon.ti, the entry for the released `kmscon`'s name, and a program that trusts that entry sees fewer of vtium's abilities than vtium has. Comments and docs describe kmscon.ti as the entry for the released `kmscon`'s name, without the fork and without the C reference's probes.

### D5: the decision records

The existing decision records stay as the history of what was decided and why. The tense pass changes only the sentences that read as if a reader could open the forks today, such as an instruction to read the C reference's code at a path or a statement of what the C reference does, and turns each into a past-tense statement of what was found. The frontmatter's `basis`, `considered` and `concern` entries stay as written, as the record convention requires. Existing `C notes` and `Where vtium departs from the C reference` sections stay, since they record what was found when the decision was made. A record that cites a deleted file keeps the citation as history.

A new record has no `C notes` section and no departures section. It argues from specifications, measurements and vtium's own needs. It may have a `Prior art` section that names other programs, the C reference among them, in the past tense, as history of what others did.

adr.yaml's comments follow D3, and its `cite.exclude` entry for tools/tier3/guest/screens/ goes once the screen scripts no longer cite the C reference's own records.

### D6: AGENTS.md and CLAUDE.md point agents at vtium alone

> Edited 2026-11-04: the maintainer deferred the private layer (the first `considered` entry). The earlier text moved the rules for using the forks into a CLAUDE.md in the directory that holds the checkout, and the provenance records, the C programs, docs/c-reference.md and the provenance checks into a private directory beside it; git keeps that text. The maintainer then chose to delete those files instead (the sixth `considered` entry).

> Edited 2026-11-07: the revisit happened. The maintainer asked that vtium relate to `kmscon` only as an external reference (the twentieth `considered` entry) and chose the option that drops the rule to design from the C reference (the twenty-first). The heading read "AGENTS.md and CLAUDE.md wait for the revisit". The earlier text kept AGENTS.md's and CLAUDE.md's rules about the C reference until the revisit, listed the lines of AGENTS.md that named files and targets this record deletes, and set out the facts about Claude Code that the revisit was to weigh for a private layer; git keeps that text.

> Edited 2026-11-07, later the same day: the maintainer asked that AGENTS.md drop its guidance about `kmscon` and point agents at vtium instead (the twenty-fourth `considered` entry). The heading read "AGENTS.md and CLAUDE.md treat kmscon as an external reference". The earlier text had AGENTS.md call the released `kmscon` an external reference that agents read like the other terminals, and keep the rule that nobody working on vtium writes to `kmscon/kmscon` or `kmscon/libtsm`; git keeps that text.

> Edited 2026-11-13: goldens are reviewed in two tiers (D10). The first paragraph's last sentence ended "until the maintainer reviews it (D1)."

AGENTS.md says that vtium's behaviour is defined by the specifications vtium cites, ADR-1000's tables and vtium's own goldens (D1, D2). It says that other terminals are external references, and that ADR-1000's tables compare vtium with the Linux console, xterm, foot, Ghostty, WezTerm and kitty, from each one's published documentation. It says that work on vtium happens only in vtium's own repositories, under the vtium organization on GitHub, and that issues, pull requests and comments about vtium go there. AGENTS.md gives no guidance about `kmscon` or `libtsm`. It no longer tells agents to read the forks, to answer a design question or diagnose a problem from the C reference's code first, or to list a departure from it. Its account of the goldens says that every golden is vtium's own and that a provisional golden judges nothing until it is accepted (D1, D10).

CLAUDE.md does not change. It imports AGENTS.md and holds nothing else.

The project's own ways, the guidance files under the checkout's uncommitted .claude/ directory, drop the same rules, and the steering session changes them.

No private layer holds rules for the forks, because AGENTS.md keeps no working rules about them that would move there (Open question 1).

### D7: CONTRIBUTING.md defines the judge before the builder

CONTRIBUTING.md first says what judges a change: the tiers from unit tests to tier 3 and the maintainer's VT review, vtium's goldens and the golden commit rule, and ADR-1000's rows with the tests tagged to them. Only then does it say how to build a change. A contribution brings its judge before its code: a test that fails before the change, a new golden marked provisional, or the ADR-1000 row it serves. A contribution that changes what vtium draws or answers brings the golden commit that records it.

### D8: a check holds the break

> Edited 2026-11-06: by the maintainer's choice (the eleventh `considered` entry), fork-refs is a check that a person or an agent runs on demand, and it joins no gate, because vtium no longer compares itself with the fork. The earlier text had CI and `make gates` run it, had it join AGENTS.md's gate line at the revisit, and skipped COPYING and LICENSE whole; git keeps that text.

> Edited 2026-11-07: at the revisit (D6), fork-refs stopped skipping AGENTS.md and CLAUDE.md, and checks them like every other file. The earlier text skipped both until the revisit; git keeps that text.

> Edited 2026-11-07: fork-refs is a gate, by the maintainer's answer in the twenty-second `considered` entry, which reverses the eleventh. Within two days of the sweep, text written for alpha.6 named the C reference in 8 places, so a check run only on demand did not hold the break. The earlier text had fork-refs run on demand and join no gate; git keeps that text.

`docs/scripts/fork-refs` fails when a committed file names the fork: the phrases "C reference", "C fork", "kmscon fork" and "libtsm fork", the repositories `aaronsb/kmscon` and `aaronsb/libtsm`, and the fork issue forms `kmscon#N` and `libtsm#N`. It leaves the plain names `kmscon` and `libtsm` to review, since D3 and D4 keep them where they name the released program, a terminal name or the licence. It also fails when a crate README has a heading `## Departures`, `## Golden differences`, `## C behaviour kept`, `## Beyond the C reference` or `## C notes`, so that nobody brings the departure lists back.

In docs/architecture/, which D5 governs, it skips the phrases and leaves the repository and issue forms checked, apart from the `said` and `via` fields of a record's frontmatter and D8's first paragraph, which lists the forms. It skips its own source and tests, which hold the patterns it looks for; the copyright notice line, by its path and its words, of the two ported files that carry one, vtium-font's sprite.rs and vtium-render's deco.rs; and the one line of COPYING that says the box sprites' geometry came by way of the fork's font_box.c, a file the released kmscon never had. LICENSE names no fork, so it needs no skip. It also skips the phrases on the two lines of the first pre-release's notes, `docs/releases/0.1.0-alpha.1.md`, that name the C reference, because release notes are dated history and keep the words GitHub shows (amended 2026-11-15, by the maintainer's decision that ADR-1509 records). It is a gate: AGENTS.md's gate line, `make gates` and CI's `adr` job run `docs/scripts/fork-refs` after `docs/scripts/issue-refs`. `make test-tools` runs its tests. It lands with the last branch of the sweep, seen to fail on the tree before the sweep and on a planted line, and to pass after.

### D9: the fonts tier 2 and tier 3 draw text with

> Added 2026-11-06 by the maintainer's decisions (the `considered` entries of that date).

Tier 2 and tier 3 judge whether vtium draws each script's characters and glyphs: Latin text with its bold and italic faces, box drawing, Chinese, Japanese and Korean characters, and color emoji. They do not judge how good a font is or how many characters it covers. So each tier draws outline text from a test font set (a frit, vtium's font set file) that names one well-known open font for each script, in the frit's fallback order: DejaVu Sans Mono, with its Regular, Bold, Oblique and Bold Oblique faces each named by `style=`, then Noto Sans CJK, then Noto Color Emoji. vtium does not search the system's fonts for a character the font set lacks. A character that no source holds draws in the built-in font, as it does in every frit.

DejaVu Sans Mono stays the first source, so the character cell stays 10x19 pixels at 16 points and 20x38 at 32 points in tier 3's configurations. Tier 3's default 2D variants and its GPU variants draw from this font set. The guest image already holds DejaVu Sans Mono and Noto Color Emoji. Noto Sans CJK comes onto the run's disc pinned, the way the showcase brings it, so the guest image does not change. Tier 2 downloads the three fonts pinned, each by its URL and SHA-256, into a cache, the way the specimens fetch theirs, and CI caches them. No font file is committed.

Tier 3's seven text screens whose goldens the C reference drew with pango (`sgr`, `colour-forms`, `underline-styles`, `underline-colour`, `strike`, `emoji` and `sixel-article`) leave the C reference's pictures before v0.1.0-alpha.6. vtium first fixes every difference that is a defect. Then each screen takes vtium's capture as its golden in a golden commit that the maintainer reviews as pictures, together with every accepted golden that the new font set moves. Three differences are vtium's own, and the new goldens record them as right: the dashed underline draws one dash in each character cell, from the cell's left edge for five eighths of its width; the letters' anti-aliasing is that of vtium's glyph engine; and a color emoji is scaled to fill the two cells the terminal gives it, where pango drew it at the font's own size inside them (the maintainer, 2026-11-06). Once this lands, no golden in the tree is a picture the C reference drew: tier 3's `goldens/gl-1280x800/`, the GL pictures kept as a record, is deleted (ADR-1303, part 7), and tier 3's goldens README describes the goldens of the minimal variants as vtium's.

The 34 screens tier 2 still owes land before v0.1.0-alpha.6 as vtium's goldens, which the maintainer reviews as pictures. That includes the screens with pictures, the render timer's on-screen display, and the two screens that need added line spacing, so line spacing (ADR-1302 D13) is built first.

### D10: goldens are reviewed in two tiers

> Added 2026-11-13 by the maintainer's decisions (the twenty-fifth, twenty-sixth and twenty-seventh `considered` entries).

vtium's goldens fall into two tiers, and each tier has its own review. In both tiers, the author of a change never accepts its own golden.

Pixel goldens judge how vtium renders. They are the goldens of tier 2 and tier 3, and the specimens. The maintainer reviews every new or moved pixel golden by eye, at its natural 1:1 resolution. A person judges the shape and flow of what is drawn better than any check does. An agent may triage a moved picture, for example by saying which change moved it and by how many pixels. Only the maintainer accepts it. The ladder below covers behaviour goldens alone.

Behaviour goldens judge what vtium does with bytes and keys: the text on the screen, the cursor, the modes and the replies. They are tier 1's goldens: vtium's own cases, the copied corpus and the behaviour scenarios. A behaviour case can be judged without the maintainer's review of each case when it meets three conditions:

- The case is readable. It is a `.case` or `.scenario` file, not an opaque `.bin` stream.
- The case cites the specification statement it tests, in a `# spec:` line.
- The case's expected result was written independently of vtium, before anyone saw vtium's output for it. Either the author wrote it from the specification, or it comes from an outside reference, such as another implementation's recorded output.

The author commits the expectation as the case's provisional golden, with the case on the provisional list, before running vtium on the case. Git then shows that the expectation came first. Where vtium disagrees, the difference shows as a diff in the next commit that changes goldens.

Each comparison of such a case climbs a ladder of three steps. The ladder covers every failing comparison, not only a new golden. A regression, where an accepted golden now fails, climbs it too.

1. **The binary comparison.** The tool compares vtium's output with the case's golden. For a new case, the tool compares the output with the independent expectation. A match needs no one to judge it.
2. **A fresh reviewer.** A fresh reviewer is an agent that did not write the change. It gets every mismatch: a regression, or a new case whose expectation and vtium's output differ. The reviewer reads the cited specification statement and the maintainer's recorded decisions, and settles the obvious cases. A case is obvious when a specification statement or a recorded decision addresses the case directly and leaves one reading. Either vtium is wrong, and the mismatch is a defect to fix while the golden stays. Or the golden or the expectation is wrong. Then it changes in a commit that changes only goldens and names the statement that settles it.
3. **The maintainer.** The maintainer gets each case the reviewer cannot settle. Such a case has more than one defensible reading, or no statement addresses it, or its reading would change a recorded decision. Each comes as a short question. The question quotes the specification, gives the readings, and says which reading vtium follows. The maintainer's answer decides. The steering session records the answer with `adr consider` in the record that governs the area. A later step 2 reviewer reads it there as a recorded decision. Until the maintainer answers, a new case stays provisional, and a change that makes an accepted golden fail does not merge. Provisional cases that wait for the maintainer may build up between reviews, and the maintainer accepts that.

The author of a change never acts as the step 2 reviewer of its own change. An author whose change makes a comparison fail either fixes vtium or reports the case for step 2, and leaves the golden as it is.

A new case whose comparison matches gets one more check before its golden is accepted, because its author wrote both the expectation and the citation. A fresh reviewer checks that each cited statement supports the expected result. The steering session then accepts the golden in a commit that changes goldens and nothing else. That commit names each case, where each expectation came from, and the reviewer's check. The maintainer does not review these goldens one by one. When a cited statement does not support its expectation, the reviewer sends the case back to its author in V2's single fix round (ADR-1505). A case still in doubt after that round goes to step 3.

An opaque `.bin` case converts to a readable case when the readable case produces the same input bytes. A `.bin` case that stays, for example one whose payload is too large to read, keeps the earlier rule: the maintainer reviews its golden.

At intervals, the maintainer looks over the behaviour tier as a whole. This review catches drift that agreement case by case cannot see. For example, many small readings, each accepted on its own, can add up to a direction the maintainer did not choose.

The drift review runs once per release candidate, as part of the maintainer's V3 look before the tag (ADR-1505). It covers each behaviour golden that changed without the maintainer since the previous release's tag. Those are the new cases a reviewer's check accepted, and the goldens a step 2 reviewer changed. The steering session finds them in the golden-only commits, because each commit names its cases. The steering session shows each case with its specification quote, its picture from `make tier1-shots` and its `make tier1-play` command.

### D11: one test repository of visual tests, in standard testing terms

> Added 2026-12-10 by the maintainer's decisions of 2026-12-09 (the twenty-eighth `considered` entry). ADR-1000, ADR-1206, ADR-1501, ADR-1504, ADR-1505, ADR-1516 and ADR-1517 carry notes of the same date that say what this decision changes for each of them.

vtium's baseline generators and comparators combine into one test repository of visual tests. Before this decision, each of tier 1, tier 2, tier 3, the specimens' test card, the VT review's pages and vtium-config's screen tests kept tests of its own. The same input was often written separately in several of them. The repository holds each visual test case once, with its baselines and its links to the requirements it verifies, and every tier runs the same test cases.

vtium uses standard testing terms from now on, in place of the words it used before. Records written before this decision keep their words as history, and this table maps each word to its standard term.

| Earlier word | Standard term | What it is |
|---|---|---|
| golden | baseline (golden master) | The stored expected output that a run is compared with. In approval testing it is the approved file, and a run's output is the received file. |
| pixel golden, behaviour golden | image baseline, state baseline | A baseline of what vtium draws, and a baseline of the terminal's state as text: the grid, the cursor and the replies. |
| provisional golden | unapproved baseline | A baseline that waits for review. It is compared and reported, and it fails no run. |
| golden commit | baseline commit | A commit that changes baselines and nothing else, and lists each value that moved and why. |
| the test card, a bare test | fixture | The bytes a test writes to the terminal, drawn bare, with no title or frame, so that it fits any grid. |
| sheet, a test on the card with its heading and guidance | test case | A fixture with its title, the requirement it traces to, its expected result and its verification steps. |
| sheet shown alone | isolated test case | A test case that runs alone, never beside another, because it animates or changes the whole screen. |
| sheet that drives vtium-config | semi-automated test | A script drives the program, and a tester verifies the end state against the declared one. |
| page | run view | As many test cases side by side as the terminal's columns hold. |
| the questionnaire | verification steps, from the acceptance criteria | What the tester is asked, and the criteria a pass must meet. |
| yes, no, unsure; notes | test result (pass, fail, blocked); tester's notes | The outcome of one execution, and the tester's free observations. |
| display sizes, CPU and GPU | test configurations, which form the test matrix | Each environment a test case runs in: the display profile, the font, the look and the render path. |
| the TSV rows, the ADRs | requirements; traceability and the traceability matrix | What a test case verifies, and the table of links between test cases and requirements. |
| a test with no reference | orphan test | A test case that traces to no requirement. A requirement that no test case verifies is a coverage gap. |
| the store | test repository | The one library of test cases, their baselines and their links. |
| comparing with the golden | oracle; image comparison with a tolerance | What decides whether a run passes or fails. |
| merging duplicates | test suite consolidation | Finding the test cases that share an intent and keeping the strongest one. |
| a use case, a `.case` file | acceptance test case, in Given/When/Then form | Preconditions, steps and expected results, the structure of Gherkin, against the acceptance criteria. It is vtium-config's, in a folder of its own, and not a test case of the test repository. It is an executable specification: it runs as a test and reads as the steps a person takes. It is test material only, and no package carries it or anything generated from it (ADR-1518, the maintainer's rule of 2026-12-15). |
| a case's machine: its files, fonts, devices and draft | preconditions (Given) | The state of vtium-config and its machine before the first step. "Fixture" stays the bytes a test writes to the terminal. |
| a case's `check` line | expected result (Then) | What must hold after a step, as a stated value or a state baseline that the oracle provides. |
| a case's step in a person's words | keyword; in Cucumber, a step | A building block of acceptance test cases. Its implementation, which Cucumber calls a step definition, is macro steps or a command. |
| the macro player | test driver, in the test adaptation layer | What controls vtium-config for a test. The acceptance test cases are the test definition layer, and the runners the test execution layer. |
| the stand-in desk and console of `sim.rs` | test doubles (stubs) | Stand-ins that give predefined answers in place of the real desk and console. With the driver they form the test harness. |
| `Expect At` | synchronization point | A check that vtium-config rests where the next keys expect, so that no key reaches the wrong screen. |
| checking the whole screen | snapshot test against a state baseline | The screen as text, compared with its approved baseline. |
| checking one line of the screen | assertion on a field found by a label-based locator | The value on the line that a label names. The player finds it as a page object would. |
| help's Show me, a fix | no testing term | An in-app guided walkthrough. The tests reuse its macros and player as their adaptation layer. |

> Added 2026-12-14 by ADR-1518, proposed for the maintainer: the rows from "a use case" on name the parts of vtium-config's acceptance tests. ADR-1518 cites the source of each term. On 2026-12-15 the maintainer chose two stores with distinct names: vtium-config's files are acceptance test cases, in a folder of their own, and "test case" alone means a test case of this repository, a fixture with its title and expected result (ADR-1518's first probe). The rows use those names.

The tiers are levels of the test matrix. Each tier runs the same test cases and shows one thing that the tier below it cannot show.

- **Tier 1 is a state snapshot test.** It writes the fixture's bytes to the terminal, draws nothing, and compares the grid, the cursor and the replies with the test case's state baseline.
- **Tier 2 is a visual regression test.** vtium's renderer draws the fixture in memory in each test configuration, and an image comparison judges the drawing against the image baseline.
- **Tier 3 is an end-to-end system test.** The installed vtium binary runs on DRM in tier 3's virtual machine and draws the fixture after a real boot.
- **The VT review is user acceptance testing.** The maintainer follows a test case's verification steps on a real VT and records a test result and notes.

A test case is 40 columns wide and up to 25 rows tall. A small console shows one test case, and an 80-column console shows two side by side in one run view.

A test case's state baseline is written from the specification wherever one exists, as D10 already asks of tier 1's baselines. Where a test case verifies a decision of vtium's own, such as a sprite's shape, its image baseline carries that decision. D10's review holds for both kinds: a state baseline climbs D10's ladder, and the maintainer approves each image baseline by eye.

Every test case runs in every test configuration by default. A test case narrows its list of configurations only with a stated reason.

Tier 3 keeps no image baseline of its own for a test case of the repository. It compares its capture with tier 2's image baseline in the same test configuration, within the tolerance vtium already declares for that comparison. A baseline the maintainer approves therefore judges both tiers.

vtium-config's text screens, the text snapshots that ADR-1206 describes, join the repository after the image tests do.

Each test case traces to a requirement. A requirement is a row of a requirement table, such as ADR-1000's tables or tools/conformance/capabilities.list, or a numbered decision of an ADR, such as this record's D10. A check fails an orphan test, a test case that traces to nothing. The check starts as a report, and it becomes a gate once every existing test case is linked. Read the other way, the same links list the coverage gaps. Outside vtium's repository, agent-ways gains a testing way that asks an agent for the link when it writes a test.

The work runs in this order. The records are amended first, and the maintainer reads them before they merge. A gap-check then reads the tests against the amended records. An inventory lists every test case in every existing store, grouped by intent, as a report for the maintainer. The test cases are then consolidated and normalized in one pass. A duplicate is retired only once the baseline of the test case that replaces it is approved. alpha.16 holds this restructure and changes no product code. alpha.15 ships with tier 3's baselines still unapproved.

## Consequences

### Positive

- A reader of the docs, the READMEs and the code meets one judge, vtium's goldens, and one description of each behaviour, in the present tense, with no program they cannot open.
- A case is judged by one golden in one place, so a reviewer reads one expected result instead of a copied golden, a list of rectangles where vtium may differ, and a README entry that explains it.
- The gate line and CI need nothing beside the vtium checkout, as before, and the Makefile loses the targets that would break when the forks are deleted.
- The check in D8 stops the break from wearing away as agents trained on the old text keep writing "the C reference".
- The maintainer's review goes where a person's eye matters most: the pixel goldens, and the behaviour cases that no statement or recorded decision settles (D10, added 2026-11-13).
- A regression that a specification statement settles is fixed, or its golden corrected, without waiting for the maintainer (D10, added 2026-11-13).
- Each accepted behaviour golden carries the specification statement that supports it and an expectation that did not come from vtium. A golden no longer rests only on vtium agreeing with itself (D10, added 2026-11-13).
- Each fixture is written once, and every tier judges the same test case, so the tiers no longer check different copies of one input (D11, added 2026-12-10).
- Each test case names the requirement it verifies, so the links show both the orphan tests and the coverage gaps (D11, added 2026-12-10).
- A reader who knows standard testing terms reads vtium's tests without learning the project's own words (D11, added 2026-12-10).

### Negative

- No independent program judges vtium any more. A wrong golden commit that the maintainer approves goes unnoticed until a person sees the screen, which is why each golden commit lists what moved.
- The golden commits for the excused cases change values, not only labels: the maintainer reviews about 85 cases where vtium's output differs from what the copied golden shows.
- The copied goldens lose the check that compared them with their records before every run; an edit to one shows only in git, as an edit to any of vtium's goldens does.
- Agents lose docs/c-reference.md, the map of how the C reference worked part by part. An agent that needs it reads git history or asks the steering session, and the maintainer watches whether agents work better or worse without it.
- Until the revisit, AGENTS.md still tells agents to read the C reference first, and fork-refs carries a skip entry for it.
- A program on a remote host reached over ssh does not know `xterm-vtium` until the entry is installed on that host, or until it reaches ncurses' own terminfo database; until then such a program falls back to what it knows of the name, or the user sets TERM to a name the host has.
- The sweep touches about 350 files across every crate and tool, in several branches, and conflicts with any work open on the same files at the time.
- Most of the 246 departure items carried reasoning. Those that are dropped keep their reasoning only in git history, and a later reader who wants it has to find the commit.
- Each checkout builds a new tier 3 base image once, about 330 MiB of packages and a file of about 1.1 GiB.
- Once the forks are deleted, nobody can check where a copied golden came from.
- A behaviour golden whose expectation and spec check are wrong in the same way is accepted. So is a golden change that a step 2 reviewer settles wrongly. Only the drift review or a user finds either (D10, added 2026-11-13).
- A behaviour case costs more to write: it needs a `# spec:` line and an expectation written before vtium runs it (D10, added 2026-11-13).
- Every existing store moves into the repository in one consolidation, and the maintainer approves each consolidated test case's baseline once more (D11, added 2026-12-10).
- The test card's 40×30 blocks become test cases of at most 25 rows, so tests that fill a block today are laid out again (D11, added 2026-12-10).
- Running every test case in every configuration multiplies the number of image baselines, until a test case states a reason to narrow its list (D11, added 2026-12-10).

### Neutral

- GitHub issues already filed stay as they are. New issues, PR bodies and commit messages follow the same rule as committed text.
- The SPDX and REUSE header sweep, which adds a licence header to every file, runs in the same quiet window as a separate commit series, so the two sweeps never edit the same lines in one commit.

### The order of the work

> Edited 2026-11-07: step 5 is done (D6).

1. This record, read by the maintainer before the sweep starts.
2. The deletions: the provenance records and the checks that read them, the C test programs, c-goldens.list and cref.rs, the provenance make targets and subcommands, and docs/c-reference.md with its menu entry, with AGENTS.md's smallest edit for them (lines 29, 74, 76 and 173) in the same branch. They come first because the copied goldens can move and change only once the records that pin their bytes are gone.
3. The goldens, one tier at a time, for the maintainer's single review pass, each tier with AGENTS.md's smallest edit for what it moves (lines 107, 108 and 113), and the last with the edit that removes the departure rule (line 117):
   - tier 1: merging tools/conformance/expected/ into the corpus is the golden commit, with the `xtgettcap` probe's expected answer; then the commit that removes expected.tsv, the probe's `departure` line and the code that checks it, and has `conformance issues` read capabilities.list alone.
   - tier 2: the copied PPMs move into tools/tier2/goldens/ with no byte changed; the golden commit for its 4 excused cases; then the commit that removes departures.tsv.
   - tier 3: the copied goldens vtium has none of its own for move into goldens/ with no byte changed, and the rest go; the golden commit for the 31 excused pairs, together with the screens' visible "kmscon" text and the goldens it moves; then the commit that removes departures.tsv.
4. The sweep, by area, each its own branch with its own review: docs and the README, docs/why-vtium.md's section among them; CONTRIBUTING.md; the crate READMEs, after step 3; code comments and strings, with docs/modes.tsv regenerated; the tools, tools/conformance/corpus/INTERFACE.md and probes.replay, the screen scripts' comments, the Makefile, the renames and tier 3's provisioning change; the decision records' tense pass and adr.yaml; and the ADR-1000 edit that drops `c_reference` and adds `linux`. Each branch makes AGENTS.md's smallest edit for anything it removes or renames that AGENTS.md names. docs/scripts/fork-refs lands with the last branch.
5. Done 2026-11-07: the revisit, AGENTS.md and CLAUDE.md (D6), and fork-refs' skip entries for them.

## Open questions

> Edited 2026-11-07: question 1 is closed. It read "Deferred to the revisit. The lean for then: a local git repository with no remote, so its history survives, and the maintainer adds a private remote if one is wanted."

1. **A private directory under version control.** Closed at the revisit (D6). The maintainer chose to treat `kmscon` as an external reference and to drop the rule to design from the C reference (the twenty-first `considered` entry). That leaves no working rules about the forks to keep privately, so no private directory is needed. The maintainer confirmed that the question closes (the twenty-third `considered` entry).

2. **Where a behaviour case's independent expectation is kept.** Closed 2026-11-13. The maintainer chose the lean (the twenty-seventh `considered` entry): the author commits the expectation as the case's provisional golden before running vtium on the case. D10 states it.
3. **Where the maintainer's answers to step 3 questions are kept.** Closed 2026-11-13. The maintainer chose the record that governs the area, through `adr consider` (the twenty-seventh `considered` entry). D10 states it.

The maintainer answered the record's other questions on 2026-11-04 (the `considered` entries), and the decision above carries each answer.

## Alternatives Considered

- **Keep the C reference as the named judge until the forks are deleted.** It leaves the work for later, but the tree keeps pointing at code an outside reader cannot open, the departure lists keep describing vtium by another program, and the maintainer decided that vtium's own output is the standard its tests compare against. Rejected.
- **Call the copied goldens vtium's as they stand and keep the excuse lists.** It needs no golden review, but about 85 of vtium's goldens would show output vtium does not produce, and every one of those cases would still need a list beside it. Rejected: the maintainer chose to replace them.
- **Keep the provenance records, the C programs and docs/c-reference.md in the tree until the revisit.** It keeps the copies checkable against their sources from the tree, but the copied goldens could not change while the records pin their bytes, so each tier would keep two golden directories, and the files would keep pulling agents toward the fork. Rejected: the maintainer chose to delete them now, and git keeps them.
- **Move those files to a private directory beside the checkout.** It keeps them at hand without committing them, but the maintainer is unsure a private layer works as intended and deferred it. Rejected for now; the revisit may take it up.
- **Rename the C reference to "the reference" and keep the departure lists.** It keeps two judges per case and a list of where vtium may differ from the one it does not follow. Rejected for one golden per case.
- **Make `kmscon` vtium's default TERM, or drop it.** As the default it would hide much of what vtium does from every program that trusts terminfo; dropped, it would leave a user whose machine or program knows only the released `kmscon` with no fallback. Rejected for D4's opt-in name.
- **Keep the private rules in a gitignored file inside the repository, such as CLAUDE.local.md or a file under .claude/.** Each worktree is a fresh checkout, and Claude Code's documentation says a gitignored CLAUDE.local.md exists only in the worktree where it was created, so worktree agents would not see it. A CLAUDE.local.md also counts as a CLAUDE.md and stops Claude Code from reading AGENTS.md under its default setting. Rejected, and kept as background for the revisit.
- **Import the private rules from the home directory in the committed CLAUDE.md.** Claude Code's documentation suggests it for sharing private instructions across worktrees, but the committed file would then name a private path that every other contributor's agent tries to import and lacks. Rejected.
- **Rewrite git history to remove the C reference.** It would break every link to an earlier commit and remove the history the maintainer wants kept, and the licence requires the notices anyway. Rejected.
- **Leave the decision records entirely untouched.** It keeps a few sentences that tell a reader to open the forks, which the maintainer asked to change. Rejected for the narrow tense pass in D5.
- **The maintainer reviews every golden, behaviour goldens included.** This was the rule until 2026-11-13. A picture of a screen's text state shows the maintainer little that a quoted specification statement does not. The maintainer's time is better spent on pixels and on disagreements. Rejected for D10.
- **A reviewer agent accepts every golden, pixel goldens included.** People judge the shape and flow of a drawing better than an agent's check does. Rejected for D10's pixel tier.
- **Accept a behaviour golden as soon as vtium's output matches its expectation, with no reviewer.** The author writes both the expectation and the citation. A citation that does not support the expectation would then pass unseen. Rejected for D10's fresh reviewer.
- **Send every behaviour mismatch to the maintainer.** Most mismatches have one reading that a statement or a recorded decision settles. The maintainer's question adds nothing to them. Rejected for D10's step 2.
- **Let the author settle the mismatches of its own change.** The author's reading of its own change is not independent of the change. Rejected: the step 2 reviewer never wrote the change.
- **No review of the behaviour tier as a whole.** Readings accepted one at a time can drift in a direction nobody chose. Rejected for D10's drift review.
