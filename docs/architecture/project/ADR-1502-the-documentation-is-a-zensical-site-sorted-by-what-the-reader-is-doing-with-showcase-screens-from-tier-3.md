---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "The maintainer wants vtium's user documentation organized by Diátaxis and published as a website with mkdocs to GitHub Pages, so people they circulate vtium to can read it. The README today is about 4,800 words and too dense for a newcomer."
    via: "the steering session, 2026-11-03, relayed by the team lead in this record's brief; the wording is the team lead's"
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The maintainer also wants showcase screenshots in place of the current minspec hero image: smooth outline-font text, emoji, CJK and shaped scripts, colors, and pictures."
    via: "the steering session, 2026-11-03, relayed by the team lead in this record's brief; the wording is the team lead's"
    paraphrase: true
  - standard: "Diátaxis (diataxis.fr), Daniele Procida's framework for technical documentation: four kinds of page, each serving one need of the reader. A tutorial is a lesson a learner follows by doing; a how-to guide gets a competent reader through one task; reference describes the machinery for looking things up; explanation gives the reasons and the context. A page that mixes two kinds serves neither reader well."
  - evidence: "the tree on integration at 85989610, measured 2026-11-03: README.md holds 4,778 words, in sections for status, features (displays, sharing the display, heads, input, fonts, pictures, the terminal, scrollback, small machines), how vtium is built against other work, a comparison with the alternatives, how vtium is judged, trying it, provenance and licence. docs/ holds 11 pages of 1,879 to 9,075 words. managing-vtium.md (4,543 words) holds the steps to install, configure, choose a font and troubleshoot beside a reference table of the keys vtium keeps for itself. heads.md (6,126 words) holds a glossary, the head file's syntax and match keys, an explanation of its two policies and the table of input routes beside its scenarios. 23 links in docs/ leave docs/ by relative path (architecture.md 2, concepts.md 5, managing-vtium.md 8, why-vtium.md 4, figures/README.md 1, and one in each of three generated specimen READMEs), and no decision record has one. Only README.md links to managing-vtium.md. docs/architecture/INDEX.md, written by `adr index`, lists all 21 records and links adr.yaml. Mermaid diagrams appear in concepts.md and in six records."
  - evidence: "PyPI, read 2026-11-03: mkdocs 1.6.1, released 2024-08-30, is the newest MkDocs; mkdocs-material 9.8.0, released 2026-10-24, is the newest Material for MkDocs; zensical 0.0.74, released 2026-10-30, is the newest Zensical; properdocs 1.6.7, released 2026-03-20, is a continuation of MkDocs 1.6 that runs MkDocs' plugins and themes."
  - upstream: "Material for MkDocs' changelog for 9.7.0 and its maintenance notice: the project is in maintenance mode, with critical bug fixes and security updates promised through 2026-11-05, and its authors' new work goes to Zensical, a successor that reads an existing mkdocs.yml as it stands and builds the same Material look. Zensical's FAQ (zensical.org/docs/community/faqs/) gives no date for a 1.0 release; third-party reports in 2026 disagree on whether its strict build checks links and anchors yet."
  - evidence: "tools/tier3/README.md at 85989610: the harness is also the way to put any test content on a real VT, and a screen is a shell script in guest/screens/; a variant names its machine, its display size through the EDID QEMU gives the guest, and its configuration; no variant draws at 1920x1080; a case with no golden fails as missing. tools/tier3/t3_pictures.py makes the test pictures from a few lines of arithmetic, so nothing is downloaded. Tier 3 runs on the maintainer's machine under QEMU/KVM, and no job in .github/workflows/ci.yml runs it."
  - evidence: "tools/specimens/README.md at 85989610: vtium ships no third-party font bytes, so the specimens' desktop font set, JetBrains Mono 2.304, Symbols Nerd Font Mono 3.4.0 and Noto Color Emoji 2.051, is pinned by URL and SHA-256 in tools/specimens/src/fonts.rs and fetched into a cache by `make specimens-fonts`; `make specimens` writes the specimen pages and images, and a branch commits them in a commit of their own."
  - evidence: "ADR-1000's features table at 85989610: `text.bidi`, bidirectional text, is supported in the `top` layer and not built yet, so vtium draws right-to-left text in the order the program sends it; the README's status lists the bold and italic faces of outline fonts as not built yet, so bold is the regular glyph widened and italic stays upright."
  - evidence: "GitHub's API, read 2026-11-03: vtium/vtium is public and has no Pages site yet (the pages endpoint answers 404); .github/workflows/ci.yml runs on every push to main and on every pull request."
  - upstream: "the C reference's last commit, read 2026-11-03: the C reference documented itself in README.md and in two man pages written in DocBook, docs/man/kmscon.1.xml.in and docs/man/kmscon.conf.5.xml.in, which its meson build turned into man pages; the fork added markdown notes under docs/fork/ and READMEs beside its harnesses. It published no website."
  - evidence: "measured 2026-11-04 with zensical 0.0.74 from PyPI, in a scratch project under target/: `zensical build --strict` exits non-zero, reporting 'page does not exist' for a link to a missing page and for a link that leaves docs_dir, and 'anchor does not exist' for a link to a missing anchor; it builds a page that is in neither nav nor not_in_nav without a warning, and its configuration code says it supports only the validation of links for now; exclude_docs keeps scripts/ and *.tsv files out of the site; a heading anchor with a letter outside ASCII resolves when toc uses pymdownx.slugs.slugify in lower case; with font = false the built site names no Google Fonts address; the theme's script names https://unpkg.com/mermaid@12/dist/mermaid.min.js; nav in zensical.toml takes nested sections and external addresses; mkdocs.yml and zensical.toml with the same settings give the same warnings; `zensical serve --strict` says strict mode is currently unsupported. PyPI: zensical needs Python 3.11 or later, ships compiled wheels for Linux on x86_64 and aarch64, and it and zensical-ui are under the MIT license."
  - evidence: "GitHub and SourceForge, read 2026-11-04: Iosevka's newest release is v34.9.1, published 2026-10-24, with PkgTTF-IosevkaTerm-34.9.1.zip among its assets, under the SIL Open Font License 1.1; Terminus's newest release is 4.49.1, under the SIL Open Font License 1.1."
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "Zensical from the start, not Material. Pin Zensical's version (0.0.74, or the latest at writing) with hashes. Use Zensical's own build and serve commands in docs.yml and make docs/make docs-serve. Keep the config in the form Zensical reads (mkdocs.yml or its own file; say which and why). Say what the record does if a pre-1.0 Zensical release breaks the build: pin back, and the strict build job catches it. Drop the Material-maintenance switch triggers, but keep the facts that led here in the context."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
    covers: [the builder]
  - operator: aaronsb
    said: "Decisions: publish the ADRs as a Decisions section (the proposal stands)."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Arabic: leave it off the scripts screen until bidi is built (the proposal stands)."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Readers: Linux users new to vtium first (the proposal stands)."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
    covers: [the readers]
  - operator: aaronsb
    said: "Address: vtium.github.io/vtium (the proposal stands)."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Showcase font: Iosevka, not JetBrains Mono. Also, the showcase must show plainly that a user can use whatever fonts they want, bitmap or outline. Add a fonts scene that shows several fonts side by side, each drawn by vtium with its name: Iosevka, a bitmap console font (a PSF), Unifont, and one more OFL outline font. Its caption says any bitmap or outline font works, through a frit. Keep the shell hero scene in Iosevka. Every font must be redistributable, pinned by URL and SHA-256."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Regenerate the showcase at each release, reviewed in the release PR (the proposal stands)."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Pages source: the maintainer sets it once. Leave that as stated."
    via: the maintainer in the steering session's interview, 2026-11-04, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    said: "Concepts become a section of the docs, one concept to a page, so a reader can open one at a time"
    via: the steering session, 2026-11-04
    paraphrase: true
  - operator: aaronsb
    said: "The showcase is organized by category, with a hero scene for each category, not one long list. The categories are: text and fonts; scripts and emoji; styles and modes; color; lines and blocks; pictures; input and pointer; small machines. The shell session stays the front page's hero. Each scene file in tools/tier3/guest/screens/ states its category in a header line '# category: NAME', and a hero scene also carries '# hero: yes'."
    via: the steering session's questions on 2026-11-14, on the wave plan
    paraphrase: true
  - operator: aaronsb
    said: "The hero rule: a card that draws something new adds a scene to its category or updates the category's hero. Cards do not run make showcase; the steering session runs it once per wave."
    via: the steering session's questions on 2026-11-14, on the wave plan
    paraphrase: true
  - operator: aaronsb
    said: "The shell screen takes a ninth value, '# category: front page'. As written."
    via: the steering session's questions on 2026-11-14, on the site records
    paraphrase: true
  - operator: aaronsb
    said: "either showcase agent or the issue, not sure which is most appropriate, should showcase some behaviors as well as visuals. for behaviors, we can use svg diagrams much like what we have in ADRs to illustrate whats happening. we do not need to describe every behavior, but ones that are notable beyond standard fbcon and possibly, items that are frequently requested in terminal applications might be worthwhile."
    via: the steering session, 2026-11-14, on the showcase
  - operator: aaronsb
    said: "Each drawing card adds the figure for the behaviour it builds; the showcase card builds the support and the first figures. As written."
    via: the steering session's questions on 2026-11-14, on the showcase's behaviour figures
    paraphrase: true
  - operator: aaronsb
    said: "Behaviour figures are still panels. As written."
    via: the steering session's questions on 2026-11-14, on the showcase's behaviour figures
    paraphrase: true
  - operator: aaronsb
    said: "A ninth category, 'displays and VTs', placed after 'input and pointer', holds a display per head with the first-match rules and the VT handover."
    via: the steering session's questions on 2026-11-14, on the showcase's behaviour figures
    paraphrase: true
  - operator: aaronsb
    said: "Existing figures are shown on the showcase as they are, with no copy: the steering session's default, to which the maintainer did not object."
    via: the steering session's questions on 2026-11-14, on the showcase's behaviour figures
    paraphrase: true
status: accepted
date: 2026-11-03
deciders:
  - aaronsb
related:
  - ADR-1500
  - ADR-1501
  - ADR-1507
  - ADR-1508
---

# ADR-1502: The documentation is a Zensical site sorted by what the reader is doing, with showcase screens from tier 3

## Summary

- **Decided:** vtium's documentation stays as markdown files under `docs/`, readable on GitHub, and is also published as a website at `vtium.github.io/vtium`. Zensical, a static site generator, builds the site from a `zensical.toml` at the repository's root. The site's menu sorts the pages by what the reader is doing, as Diátaxis does: tutorials, how-to guides, reference and explanation, then the decision records and a section for contributors. No existing file moves, apart from `concepts.md`, which became the section `docs/concepts/` (edited 2026-11-04, D1; it read "No existing file moves."). `managing-vtium.md` and `heads.md`, which mix kinds of page, are split, and two tutorials are written: "Try vtium on one VT" and "Your first frit". The README shrinks to a short front door. A link that leaves `docs/` is a full GitHub address, so it works in both places. A GitHub Actions workflow publishes `main` to GitHub Pages, and a CI job on every pull request builds the site in strict mode, which fails on a broken link or anchor; a Rust test fails on a page missing from the menu. New showcase screens, vtium's own drawing on a VT of tier 3's QEMU guest at 1920x1080 in Iosevka, replace the small-machine screens at the top of the README, and one of them shows four fonts side by side, bitmap and outline, to say that any font works. The showcase page sorts the screens into nine categories, and each category opens with a hero screen of its own (edited 2026-11-14, D6; it read "eight categories"). A card that makes vtium draw something new adds a screen to its category or updates that category's hero (edited 2026-11-14, D6). The showcase also shows some behaviours, things vtium does over time or in answer to input, as SVG figures on each category's page (edited 2026-11-14, D6). The screens are committed, made again once per wave of work and before each release, and judge nothing (edited 2026-11-14, D6; it read "They are committed, regenerated at each release, and judge nothing.").
- **Trades away:** one more toolchain, Python with Zensical and its pinned dependencies, used only to build the site, on a generator that has not reached its 1.0 release, so a newer release may change or break the build. The README stops being the place that says everything. Each wave of work and each release gains a tier 3 run and a commit of new images, and the repository grows by those images (edited 2026-11-14, D6; it read "Each release gains a tier 3 run and a commit of new images").
- **One-way?** No. The pages stay plain markdown, and `zensical.toml`, one workflow and one Rust test are all the site adds; removing them removes the site. The site's address is the hardest thing to change once people have it, and GitHub Pages redirects the `github.io` address to a custom domain once one is set.
- **Probes:** *Confident (the readers):* the people you send vtium to run Linux but have never seen vtium, and the first thing they want is to try it on one VT and get back to their desktop safely; then to pick a font; then to look things up. The order of the menu and the two tutorials are built for them. *Not confident (the builder):* Material for MkDocs, which you named, stops getting fixes two days from now. This record builds with it anyway, pinned, and keeps `mkdocs.yml` to what Zensical, its authors' successor, also reads, so the switch later is a change of the build command. You may prefer to start on Zensical now, which is still before its 1.0 release.
- **Answered 2026-11-04** (`considered`): the readers are Linux users new to vtium, as proposed; the builder is Zensical from the start, which this record now decides.
- **Inversion:** Between "the README is the documentation" (one long page on GitHub, nothing to build or publish, and a newcomer lost in it) and "a documentation project of its own" (a separate site with its own copies of the text, which drifts from the code). The answer keeps one copy of each page in `docs/`, readable on GitHub as it is, and makes the site a second view of the same files.

## Context

vtium's maintainer wants to circulate vtium to people outside the project, and wants them to have documentation they can read. Today the README is that documentation's front door, and at about 4,800 words it is the whole story in one page: what vtium draws, how it shares the display, how it is judged, how it compares with other consoles, and how to try it. Beyond the README, `docs/` holds eleven pages. Some are written for a user, such as `why-vtium.md`, `concepts.md`, `managing-vtium.md`, `config.md` and `heads.md`, and some for a contributor, such as `architecture.md`, `c-reference.md` and `vt-review.md`. Nothing tells a newcomer which page to read first, and two of the user pages mix steps with reference tables and explanation.

Diátaxis is a way of sorting documentation by what the reader is doing at the moment they open a page. A reader who is learning wants a tutorial: a lesson that works if followed step by step. A reader with a task wants a how-to guide. A reader who needs a fact wants reference. A reader who wants to understand wants explanation. In this record a mode is one of those four kinds of page.

A static site generator turns a folder of markdown files into a website of plain HTML, CSS and JavaScript files that any web server can serve. GitHub Pages serves such a site from a repository at no cost, at `OWNER.github.io/REPOSITORY`. The maintainer first named mkdocs with the Material theme, the usual pair for this: a menu along the top, search that runs in the reader's browser, and a light and a dark look. Material's authors put it into maintenance mode on 2025-11-05, with critical fixes and security updates promised until 2026-11-05, and moved their work to Zensical, a new generator that builds the same look and reads an existing `mkdocs.yml`. MkDocs itself has had no release since 1.6.1 in August 2024. Zensical is at 0.0.74, released 2026-10-30, and has given no date for its 1.0. Given those facts, the maintainer chose Zensical from the start. Measured on 0.0.74, Zensical's strict build fails on a link to a missing page, on a link to a missing anchor and on a link that leaves the folder it builds, and it does not report a page that the menu leaves out.

The README's two images are tier 3 goldens: vtium's minspec build at 640x480 and 320x240, in a bitmap test font. They prove that vtium works on a small machine, and that is what they show a newcomer first. The maintainer wants the first image to show what vtium can do on an ordinary monitor instead: outline fonts drawn smoothly, color emoji, Chinese, Japanese and Korean (CJK) text and scripts that need shaping, color, and pictures. The maintainer also wants the showcase to show plainly that a user can draw vtium in whatever font they want, bitmap or outline. Tier 3 is vtium's harness that boots vtium's install tree in a QEMU/KVM guest, drives it on a real kernel VT with a KMS display device, and captures the screen; a golden is a saved capture that a later run is compared against.

## Decision

### D1: the pages, sorted by what the reader is doing

The site's menu has seven sections, in this order: Home, Tutorials, How-to guides, Reference, Explanation, Decisions and For contributors. Each user page belongs to one of the four modes. The figure shows the map, with each new page marked.

![A map of the documentation site. Across the top, the Home section: the home page and the showcase. In the middle, four boxes in a two by two grid: the left column holds pages that teach by doing, the right column pages that explain; the top row is for a reader who is learning, the bottom row for a reader at work. Tutorials, top left: Try vtium on one VT, and Your first frit. Explanation, top right: Why vtium, which takes the README's comparison with the alternatives, and Concepts, which takes heads.md's two policies and the way back in. How-to guides, bottom left: Running vtium day to day, the index, then Install vtium and give it VTs, Configure vtium, Choose a font, Set up heads, and Find out what went wrong. Reference, bottom right: What vtium does, Keys, Configuration keys, The head file, Modes, systemd, logind and PID 1, and Specimens. Across the bottom, two more sections: Decisions, the decision records reached through their index, and For contributors: Architecture, The C reference, The VT review, and links to AGENTS.md and CONTRIBUTING.md on GitHub.](figures/ADR-1502-site-map.svg)

> Edited 2026-11-04: the maintainer asked for the concepts to become a section of the docs, one concept to a page, so a reader can open one at a time (`considered`). `docs/concepts.md` became the folder `docs/concepts/`: an index, `docs/concepts/index.md`, and a page for each concept. It read: "Every existing page keeps its path." The site still serves the index at `/concepts/`, where it served the old page, so the site's address for the concepts keeps working, but a link to an anchor of the old page lands on the index, and a link to the old file's path on GitHub breaks. No stub page stays at `docs/concepts.md`, since it and `docs/concepts/index.md` would both claim `/concepts/`. Where the rest of D1 names `concepts.md`, it means the page as it was before the split.

Every existing page keeps its path, apart from `concepts.md`, which became the section `docs/concepts/`. The menu, not the folder a file sits in, says which mode a page belongs to, so each page's address on the site and the links other pages hold keep working. New pages sit beside the existing ones, directly in `docs/`.

This table maps each existing page to its mode and says what changes:

| Page | Mode on the site | What changes |
|---|---|---|
| `README.md` | not on the site: the front door on GitHub | shortened (D2); each of its sections moves to the page this table names for it |
| `docs/why-vtium.md` | Explanation | takes the README's comparison with the other consoles, its table and its sources |
| `docs/concepts/` | Explanation | takes `heads.md`'s explanation of the two policies and of the operator's way back in (an operator's head, and recovery from outside); a section since 2026-11-04, an index and one page for each concept |
| `docs/managing-vtium.md` | How-to guides | split: its sections become the guides below, and the file stays at its path as the index of the How-to section, a short page that lists each guide |
| `docs/heads.md` | How-to guides | split: it keeps its scenarios, each a complete head file for one setup, as the guide "Set up heads"; its terms, the head file's syntax and match keys, the table of input routes and the steps for an invalid file move to the new reference page `head-file.md` |
| `docs/config.md` | Reference | none; it is generated from the key table in `crates/vtium-settings/src/keys.rs` |
| `docs/modes.md` | Reference | none; it is generated from the mode table in `crates/vtium-term` |
| `docs/systemd.md` | Reference | none |
| `docs/specimens/` | Reference | its generator writes each link that leaves `docs/` as a full address (D4) |
| `docs/heads/*.conf` | published as files | linked from `heads.md` and `head-file.md` |
| `docs/architecture.md` | For contributors | takes the README's "How vtium is built against other work" |
| `docs/c-reference.md` | For contributors | none |
| `docs/vt-review.md` | For contributors | takes the development VT from `managing-vtium.md`'s tips, where it repeats what this page already says about `make vt-install` |
| `docs/architecture/` | Decisions | none; `INDEX.md` is the section's page, and each record is reached through it |
| `docs/figures/` | published as images | its `README.md`, a note on how each figure is made, is left off the site, as is each `README.md` under `docs/architecture/*/figures/` |
| `docs/scripts/`, `docs/modes.tsv`, `docs/architecture/term/ADR-1000-*.tsv` | not published | a page links a TSV by its GitHub address, where GitHub draws it as a table |

`managing-vtium.md` becomes these guides:

- `install.md`, "Install vtium and give it VTs": its Installation section (Arch Linux, from a checkout, giving vtium a VT, moving from `kmscon`, upgrading and removing) and the tip on sharing VTs with `kmscon`.
- `configure.md`, "Configure vtium": its Configuration section and the tip on blanking from a script.
- `fonts.md`, "Choose a font": its Fonts section.
- `troubleshooting.md`, "Find out what went wrong": its Troubleshooting section.
- `keys.md`, "Keys", a reference page: its Usage section, which is a table of the keys vtium keeps, the selection, and the terminal type sessions get.

The README's sections go to these pages:

- "What it does", its status and "Small machines" with the measured figures go to a new reference page, `features.md`, "What vtium does". A passage that `concepts.md` already explains, such as how vtium hands the display over at a VT switch, is said once, in `concepts.md`, and `features.md` links it.
- "vtium beside the alternatives" goes to `why-vtium.md`.
- "How it is judged" is already explained in `concepts.md`, and in detail in `architecture.md`; the README keeps one sentence and a link.
- "Trying it" goes to the tutorial "Try vtium on one VT" and to `install.md`.
- "How vtium is built against other work" goes to `architecture.md`.
- "Provenance" and "Licence" stay in the README, shortened.

Two tutorials are new:

- **"Try vtium on one VT"** (`tutorial-try-vtium.md`). The reader installs the package, or builds from a checkout where there is no package, gives vtium one VT with `vtium console enable N`, switches to it with Ctrl+Alt+F*N*, logs in, tries what vtium draws, switches back to the desktop, and then takes the VT back with `vtium console disable N` and removes the package. It is written so that a reader who follows it never loses their desktop, and it says at each step what the reader should see.
- **"Your first frit"** (`tutorial-first-frit.md`). A frit is a font set file, `/etc/vtium/fonts/NAME.vtfrit`, that lists a font's sources in order. The reader runs `vtium config tui` in a vtium console, moves the highlight through the fonts and watches the live console change, saves a choice through `sudo vtium-config apply`, restarts that VT's vtium, and sees the font at start.

> Edited 2026-11-04: the work that builds the site keeps `tutorial-first-frit.md` as a short page that says the tutorial is coming, and leaves it out of the menu, in `not_in_nav`, until it is written from the maintainer's own session with vtium config; it then joins the Tutorials section. The site map figure shows the menu as it stands once the tutorial is written. This entry read "The reader runs `vtium config`", and `vtium config` alone prints its usage; `vtium config tui` opens the tool.

The For contributors section lists `architecture.md`, `c-reference.md` and `vt-review.md`, and links `AGENTS.md`, `CONTRIBUTING.md` and the crates' folders by their GitHub addresses. Contributor pages keep their present shape; this record sorts only the user pages into modes.

The Decisions section publishes every decision record, reached through `docs/architecture/INDEX.md`. The records hold the maintainer's quoted words and their reasons, which are public in the repository already; on the site a reader who asks "why does vtium do this?" can follow a link from an explanation page into the record.

> Note 2026-11-14: two records proposed on this date add parts to the site that this record's map and menu do not show yet. ADR-1507 adds a generated reference page for each escape sequence vtium understands, and man pages generated from the same kind of source. ADR-1508 adds the crates' interfaces under `/api/` and a page for each release. Each record says where its pages sit in the menu. The map and the menu in D3 change when those records are accepted and their pages are built.

### D2: the README and the home page

(Amended 2026-11-14: ADR-1509 D1 and D8 replace the shape this decision gives the README and the home page. The maintainer approved the new front pages on 2026-11-14. The rest of this record stands.)

The README stays the front door on GitHub, and becomes short: the name; one sentence saying what vtium is; one paragraph saying why it exists; the showcase's hero image (D6) with its caption; the release and a one-line status with a link to `features.md`; a "Try it" line that links the tutorial; a "Documentation" list that links the site and each of its sections; one sentence on how vtium is judged; and the provenance and licence, shortened. It links pages under `docs/` by relative path, so it reads the same in any clone, and links the site once, at the top.

The site has its own home page, `docs/index.md`: the same sentence and paragraph, the hero image, four short doors into the four modes with one line each on who each is for, and links to the GitHub repository and its releases. The one-paragraph pitch is the one passage the README and the home page both hold, since each is the first page of its own place.

The two small-machine screens, the 640x480 and 320x240 goldens, stay in the README below the hero, as the proof that the same console runs on a 512 MB board, and appear on the home page beside the "What vtium does" door.

### D3: Zensical and its configuration

> Edited 2026-11-04: the maintainer chose "Zensical from the start, not Material" (`considered`). It read: "`mkdocs.yml` sits at the repository's root", built by mkdocs 1.6.1 with mkdocs-material 9.8.0, kept to what Zensical also reads, with a move to Zensical or ProperDocs when an advisory, a failed install or Zensical's 1.0 called for it.

Zensical builds the site. Its configuration is `zensical.toml`, at the repository's root. Zensical reads `mkdocs.yml` as well, but its own TOML file is the form its documentation describes and recommends for a new site, and it names functions, such as the heading slug function and the Mermaid fence, as plain strings, where `mkdocs.yml` names them with YAML tags that only a Python YAML loader understands. A Rust test reads the same file (below). In `zensical.toml`, under `[project]`:

- `docs_dir` is `docs`, and `site_dir` is `target/site`, inside the `target/` directory that git already ignores.
- `site_url` is `https://vtium.github.io/vtium/`, `repo_url` is the GitHub repository, and `edit_uri` points each page's edit link at its file on `main`.
- The theme has its menu tabs, sections and section index pages, a button back to the top, and a copy button on code blocks, and a light and a dark palette with a switch between them. `font = false` stops the theme from loading its fonts from Google, so the page uses the reader's own fonts.
- The only plugin is the built-in search, which runs in the reader's browser. The site uses no other plugin.
- The markdown extensions are tables, `toc` with a permalink on each heading, `attr_list` and `md_in_html` (for the `<img width>` the specimen pages use), `admonition`, and pymdown-extensions' `highlight`, `superfences` with the custom fence that draws Mermaid diagrams, and `slugs`. The `toc` extension forms each heading's anchor with `pymdownx.slugs.slugify` in lower case, which keeps letters outside ASCII as GitHub does, so a link to `page.md#a-heading` reaches the same heading on GitHub and on the site.
- `exclude_docs` leaves out `scripts/`, every `*.tsv` file and each `README.md` under a `figures/` directory. `adr.yaml` stays published as a file, since `INDEX.md` links it.
- `not_in_nav` names the pages that are reached by a link and not from the menu: the decision records, which `INDEX.md` links, the specimen profile pages, which `specimens/README.md` links, and `tutorial-first-frit.md` until it is written (D1).
- `zensical build --strict` fails on every warning: a link to a missing page, a link to a missing anchor, and a link that leaves `docs/`.

Zensical's strict build does not report a page that the menu leaves out, so a Rust test does. A small workspace crate, `tools/site`, holds one test that reads `zensical.toml` with the `toml` crate and fails when a markdown page under `docs/`, apart from the files `exclude_docs` leaves out, is neither in `nav` nor matched by `not_in_nav`, and when `nav` names a file that does not exist. It runs in `cargo test --workspace`, so it is part of the local gates and needs no Python.

The menu, in `zensical.toml`'s `nav`, reads:

> Edited 2026-11-04: "Your first frit" leaves the Tutorials section until it is written (D1). The listing below matches `zensical.toml`.

> Edited 2026-11-04: Concepts became a section, an index and one page for each concept (D1). It read: `{ "Concepts" = "concepts.md" },`.

```toml
nav = [
  { "Home" = ["index.md", { "Showcase" = "showcase/README.md" }] },
  { "Tutorials" = [
      { "Try vtium on one VT" = "tutorial-try-vtium.md" },
  ] },
  { "How-to guides" = [
      "managing-vtium.md",
      { "Install vtium and give it VTs" = "install.md" },
      { "Configure vtium" = "configure.md" },
      { "Choose a font" = "fonts.md" },
      { "Set up heads" = "heads.md" },
      { "Find out what went wrong" = "troubleshooting.md" },
  ] },
  { "Reference" = [
      { "What vtium does" = "features.md" },
      { "Keys" = "keys.md" },
      { "Configuration keys" = "config.md" },
      { "The head file" = "head-file.md" },
      { "Modes" = "modes.md" },
      { "systemd, logind and PID 1" = "systemd.md" },
      { "Specimens" = "specimens/README.md" },
  ] },
  { "Explanation" = [
      { "Why vtium" = "why-vtium.md" },
      { "Concepts" = [
          "concepts/index.md",
          { "What vtium is" = "concepts/what-vtium-is.md" },
          { "The suite" = "concepts/suite.md" },
          { "Deployment and start-up" = "concepts/start-up.md" },
          { "Heads" = "concepts/heads.md" },
          { "Fonts, generated at run time" = "concepts/fonts.md" },
          { "Using vtium" = "concepts/using-vtium.md" },
          { "How vtium is judged" = "concepts/how-vtium-is-judged.md" },
          { "How vtium is built" = "concepts/how-vtium-is-built.md" },
          { "What vtium does not do" = "concepts/what-vtium-does-not-do.md" },
      ] },
  ] },
  { "Decisions" = "architecture/INDEX.md" },
  { "For contributors" = [
      { "Architecture" = "architecture.md" },
      { "The C reference" = "c-reference.md" },
      { "The VT review" = "vt-review.md" },
      { "AGENTS.md" = "https://github.com/vtium/vtium/blob/main/AGENTS.md" },
      { "CONTRIBUTING.md" = "https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md" },
      { "The crates" = "https://github.com/vtium/vtium/tree/main/crates" },
  ] },
]
```

Zensical has not reached 1.0, so a newer release may change its configuration, its warnings or the pages it builds. The pin (D5) keeps every build on the version it names. A newer Zensical enters only through a commit that changes the pin, and that commit's pull request runs the strict build and the menu test and shows the built site. When a release breaks the build, the pin stays at the last version that built cleanly, or goes back to it if the break shows only later, and the change of pin waits for a release that builds.

### D4: links that work on GitHub and on the site

- A link from one page under `docs/` to another is relative, such as `[the frit](concepts/fonts.md#the-frit)`. It works on GitHub and on the site, and the strict build checks it and its anchor.
- A link that leaves `docs/` is a full address on `main`: `https://github.com/vtium/vtium/blob/main/PATH` for a file and `https://github.com/vtium/vtium/tree/main/PATH` for a folder. This covers `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `COPYING`, `LICENSE`, each crate's README, everything under `tools/`, source files and the TSV tables. It works in both places. A relative link out of `docs/` fails the strict build, because Zensical cannot find the page.
- A page names a GitHub issue as a link, `[the libseat issue](https://github.com/vtium/vtium/issues/N)`, as the README already does. A reference written as `vtium/vtium#N` reads as plain text on the site.
- The programs that generate pages, `config.md`, `modes.md` and the specimen pages, write their links by the same rules.
- An image a page shows lives under `docs/`. The README, outside `docs/`, shows the showcase's images from `docs/showcase/`.

The 23 relative links that leave `docs/` today change to full addresses in the work that builds the site.

### D5: publishing

> Edited 2026-11-04: the maintainer chose Zensical (`considered`). It read: the packages "are pinned in `tools/site/requirements.txt`, compiled from `tools/site/requirements.in` (`mkdocs==1.6.1`, `mkdocs-material==9.8.0`)", and the jobs ran `mkdocs build --strict`.

- A workflow of its own, `.github/workflows/docs.yml`, has two jobs. The `docs` job runs on every pull request and on every push to `main`: it installs the pinned packages, runs `docs/scripts/adr index -y` and fails if `docs/architecture/INDEX.md` changed, so no record is left out of the Decisions section, and runs `zensical build --strict`. The `deploy` job runs only on a push to `main`, after `docs` passes, and publishes the built site with GitHub's `upload-pages-artifact` and `deploy-pages` actions. Only the deploy job holds the `pages: write` and `id-token: write` permissions. A second push while a deploy runs waits for it.
- The site publishes `main` only. A pull request's build is checked and not published, and `integration` and `stage` are never published.
- The `docs` job is one of the CI jobs every pull request to `main` must pass. It is not one of the 16 gates in AGENTS.md's gate line, because it installs Python packages from PyPI; the menu test in `tools/site` does run in the gates. `make docs` runs `zensical build --strict` on this machine, in a virtual environment under `target/site-venv`, and `make docs-serve` runs `zensical serve`, which shows the site at `http://localhost:8000` and rebuilds it as the author edits. `zensical serve` has no strict mode, so `make docs` is the check. The author of a change under `docs/` runs `make docs` before review; a machine without network access cannot, and the CI job runs it regardless.
- The packages are pinned in `tools/site/requirements.txt`, compiled from `tools/site/requirements.in` (`zensical==0.0.74`, the newest release on 2026-11-04) with the hash of every file of every package, the dependencies included, and installed with `pip install --require-hashes`. Zensical ships a compiled wheel for each platform, and the hashes cover the x86_64 and aarch64 Linux wheels alike. The CI job uses Python 3.12, which Zensical accepts (it needs 3.11 or later) and which is the oldest Python tier 3's harness accepts. A change of the pin is a commit of its own.
- The address is `https://vtium.github.io/vtium/`.
- The repository's Pages setting must name GitHub Actions as the site's source before the first deploy. Only an administrator of the repository changes it, so the maintainer does, once.
- The theme draws a Mermaid diagram with Mermaid's script, which it loads from `unpkg.com` on a page that holds a diagram. That is the one file the site loads from elsewhere; serving the script from the site itself is a later change, if the maintainer wants no outside load at all.

### D6: the showcase screens

> Note 2026-12-08: the docs site carries Open Graph and Twitter card tags on every page, through the Zensical theme override `tools/site/theme/main.html`, and the hero picture of the showcase is the preview a shared link shows. The docs workflow checks every built page for the tags.

> Edited 2026-11-04: the maintainer chose Iosevka in place of JetBrains Mono, and asked for a scene that shows several fonts side by side, bitmap and outline (`considered`). It read: "JetBrains Mono, Noto Sans CJK, Noto Sans Devanagari, Noto Naskh Arabic, Noto Color Emoji, and Symbols Nerd Font Mono for the prompt's symbols", and seven scenes, without the fonts scene.

> Edited 2026-11-14: the maintainer decided that the showcase is sorted by category, with a hero screen for each category in place of one long list, and that a card which draws something new adds a screen to its category (`considered`). The bullets "The categories", "The header lines", "The page" and "The hero rule" are new. The edited bullets below each carry a note with what they read before.

The showcase is a set of screens that show a newcomer what vtium draws on an ordinary monitor. Each is vtium's own output, captured by tier 3 from a VT of its QEMU/KVM guest. In this section a scene is one screen of the showcase, drawn by one script. A category is a group of scenes about one part of what vtium draws, and a category's hero is the one scene that stands for the whole category.

- **The variant.** A new tier 3 variant, `showcase-1920x1080`, runs the default machine (4 vCPUs, 4096 MB) with a `virtio-vga` display whose EDID gives 1920x1080, and an install tree built with the `images` feature. It draws on the CPU renderer, vtium's default. It runs only when named.
- **The screens.** Each scene is a shell script, `tools/tier3/guest/screens/showcase-NAME.sh`, that writes fixed bytes, so every run draws the same screen. Each draws in Iosevka, with the other fonts below as fallbacks for what Iosevka lacks, apart from the fonts scene:
    1. `showcase-text`: prose and a code listing, with color and the underline styles.
    2. `showcase-emoji`: color emoji beside text, with sequences joined by zero-width joiners, flags, keycaps and skin tones.
    3. `showcase-scripts`: Chinese, Japanese and Korean, and Devanagari, each line with its English beside it.
    4. `showcase-fonts`: four fonts, each drawn by vtium in a band of its own that starts with the font's name and whether it is a bitmap or an outline font, then the same sentence, digits, symbols and a line of box drawing: Iosevka, Terminus as a PSF console font, GNU Unifont, and JetBrains Mono. Its caption says that vtium draws any bitmap or outline font the user names in a frit, and links the tutorial "Your first frit".
    5. `showcase-color`: the 16 colors, the 256-color palette, 24-bit gradients and vtium's named palettes.
    6. `showcase-boxes`: a dashboard drawn by the script with box drawing, block elements, Braille and sextants.
    7. `showcase-pictures`: a sixel picture and a kitty picture, both computed by a script in vtium's tree, in the way `t3_pictures.py` computes tier 3's test pictures.
    8. `showcase-shell`: a shell session the script writes byte for byte, a prompt, commands and their output, in the way tier 3's `small-console` screen does. It shows several of the above at once and is the hero image of the README and the home page.
> Edited 2026-11-14: the maintainer added a ninth category, displays and VTs, after input and pointer (`considered`). The next bullet read: "The showcase sorts its scenes into eight categories, in this order: text and fonts; scripts and emoji; styles and modes; color; lines and blocks; pictures; input and pointer; small machines. The shell session stands apart from the eight." The category table had no row for displays and VTs.

- **The categories.** The showcase sorts its scenes into nine categories, in this order: text and fonts; scripts and emoji; styles and modes; color; lines and blocks; pictures; input and pointer; displays and VTs; small machines. The shell session stands apart from the nine. It is the front page's hero: the first image of the showcase page, and the image the README and the home page show (D2). The scenes start out in these categories, and later cards change the list by the hero rule below:

    | Category | Scenes | Hero |
    |---|---|---|
    | text and fonts | `showcase-fonts` | `showcase-fonts` |
    | scripts and emoji | `showcase-scripts`, `showcase-emoji` | `showcase-scripts` |
    | styles and modes | `showcase-text` | `showcase-text` |
    | color | `showcase-color` | `showcase-color` |
    | lines and blocks | `showcase-boxes` | `showcase-boxes` |
    | pictures | `showcase-pictures` | `showcase-pictures` |
    | input and pointer | none yet | none yet |
    | displays and VTs | none yet; it starts with figures ("Behaviour figures" below) | none yet |
    | small machines | the two small-machine goldens | `small/small-console.png`, the 320×240 screen |

    `showcase-text` sits in styles and modes because it shows the underline styles, italic, strike, dim, overline, and raised and lowered text. The small machines category holds the two tier 3 goldens that `make showcase` copies. They are not scenes of the showcase variant, so they carry no header lines. Their hero is the 320×240 screen, because it shows the smallest display vtium supports. A new category is the maintainer's call. A card whose new drawing fits no category says so to the steering session, which asks the maintainer.
- **The header lines.** Each scene's script states its category in its header comment, in a line `# category: NAME`, where NAME is the category's name as the list above spells it, such as `# category: scripts and emoji`. The hero of a category also carries a line `# hero: yes`. The shell session carries `# category: front page`, a value that only the shell session may use. A scene made of several captures, as the fonts scene is, carries the two lines in the file whose header gives the image its caption, `showcase-fonts.inc`, and its band scripts carry neither line. The showcase reads these two lines and keeps them out of the caption and the alt text. A check in tier 3's tests (`ShowcaseTest`) fails when a scene names no category or a category the list does not name, when a category that has scenes has no hero or more than one, and when a scene other than the shell session names the front page.
- **How the showcase finds its scenes.** Today `t3_showcase.py` lists the scenes by name, in `SCENES`, and the images the page shows, in `IMAGES`, and `t3_evaluate.header` reads each scene's caption and `# alt:` lines from its script. From this amendment on, the showcase variant takes as its scenes every script `guest/screens/showcase-*.sh` whose header names a category, so a card adds a scene by adding its script and edits no list. The fonts scene stays the one image that `make showcase` composes from several captures, and its four band scripts stay listed in `t3_showcase.py`. A scene's image is `docs/showcase/NAME.png`, where NAME is the script's name without `showcase-`, as today. The shell session's image keeps the name `hero.png`, which the README and the home page show.
- **The page.** `docs/showcase/README.md` stays the showcase's page in the menu. It opens with the front page's hero and its caption. Then it has one section for each category that has scenes, in the order of the list above. Each section shows the category's hero with its caption and links the category's own page. A category with figures and no scenes yet shows its first figure in place of a hero. A category with neither scenes nor figures does not appear (edited 2026-11-14; it read "A category with no scenes yet does not appear."). Each category has a page, `docs/showcase/SLUG.md`, where SLUG is the category's name in lower case with each space a hyphen, such as `scripts-and-emoji.md`. That page shows every scene of the category, the hero first and then the others in the order of their names, each with its alt text and caption. The category pages are reached from the showcase page and stay out of the menu. "How these screens are made" stays at the end of the showcase page.
- **The hero rule.** A card that makes vtium draw something it did not draw before adds a scene for it to that thing's category, or changes the category's hero so that the hero shows it. The new scene keeps to "Only what vtium draws right" below. The card checks its scene with `make test-tools`, in which `ShowcaseTest` runs each scene on the host. The card does not run `make showcase`. The steering session runs `make showcase` once per wave of work, on the wave's merged tree, and the first capture of a new scene comes from that run.

> Edited 2026-11-14: the maintainer asked for the showcase to show some behaviours as well as pictures, as SVG figures like the records' figures, for behaviours that are notable beyond the Linux framebuffer console or that people often ask terminals for (`considered`). The bullets "Behaviours", "Behaviour figures", "Which behaviours get a figure", "Who draws the figures" and the table of candidates are new. Before this note, the showcase held only captures of scenes.

- **Behaviours.** The showcase shows behaviours as well as pictures. A behaviour is something vtium does over time or in answer to input, which one screenshot cannot show. Examples are how a double-size line holds half the columns, how a picture scrolls with its text, and how link hints label the links on the screen.
- **Behaviour figures.** A behaviour is shown as a figure: an SVG written by hand, made as `docs/AGENTS.md` asks of every figure in `docs/figures/`. The figure uses the vocabulary of the figures already there: DejaVu Sans Mono, a white page, and their colors, line styles and legend. A behaviour that happens over time is drawn as a row of numbered panels, one for each step, so that the figure reads the same on GitHub, on the site and on paper.
    - *Where a figure lives.* A showcase figure is `docs/figures/showcase-NAME.svg`, with a row in `docs/figures/README.md` that says what it shows and how it is made. It lives there, and not under `docs/showcase/`, because `make showcase` rewrites that folder. An existing figure under `docs/figures/` that already shows a behaviour, such as the VT handover, is used as it is, with no copy.
    - *How a figure cannot drift.* Each figure has a claim file beside it, `docs/figures/showcase-NAME.claims.tsv`. It lists each box, step and arrow with the file and the symbol it rests on, and at least one row names a test that drives the behaviour. `docs/scripts/claims` then fails when a symbol the figure rests on goes away, and the change that removed the symbol updates the figure with it.
    - *Where a figure shows.* Each figure's SVG starts with comment lines that match a scene's header lines: `<!-- category: NAME -->`, then its caption in `<!-- caption: ... -->` lines and its alt text in `<!-- alt: ... -->` lines. `make showcase` places each figure on its category's page, after that category's scenes, under the heading "How it behaves". `ShowcaseTest` fails when a showcase figure names no category or an unknown one, lacks a caption or alt text, or has no claim file.
    - *Only what vtium does.* A figure shows only behaviour that vtium has built, as a scene shows only what vtium draws right. A figure judges nothing, and the maintainer reviews new and changed figures with the showcase's images.
- **Which behaviours get a figure.** Not every behaviour gets one. A behaviour gets a figure when it is notable beyond the Linux framebuffer console (fbcon), the text console the kernel draws itself, or when people often ask terminals for it. The maintainer picks the figures from the list of candidates below, and a card that builds a new behaviour asks the steering session whether the behaviour joins the list.
- **Who draws the figures.** The showcase card of the second wave adds the figure support: the comment lines, the "How it behaves" sections, the checks in `ShowcaseTest`, and the first two or three figures, for behaviours vtium already has. After that, the hero rule covers figures too: a card that builds a behaviour on the list adds that behaviour's figure in the same change, as it adds a scene for something new it draws.

The first list of candidates follows, grouped by category. "Today" means the behaviour is on `integration` now. "This wave" and "Wave 2" or "Wave 3" mean the wave plan's card that builds it. Two candidates fit none of the first eight categories, and the maintainer added the ninth, displays and VTs, for them (edited 2026-11-14; it read "so they sit under a ninth category that the maintainer has not decided yet").

| Category | Behaviour | What the figure shows | Why it qualifies | When |
|---|---|---|---|---|
| text and fonts | Double-size lines | A line set to double width holds half the columns. The cursor and the margins count at half width, and a double-height pair draws the top half of each glyph on one line and the bottom half on the next. | fbcon has no double-size lines | this wave |
| text and fonts | A font switch from inside the session | A program asks for another font set with OSC 50, the console redraws in it, the query names it, and the program switches back to the starting font by that name. | fbcon changes its font only for the whole VT, through `setfont` run as root | today |
| text and fonts | A fallback font for each character | One line of Latin, Chinese and emoji, each character tagged with the font of the font set it came from, in the font set's order. | fbcon holds one font of at most 512 glyphs | today |
| text and fonts | Scaled runs of text | A program sizes a run of text at twice or three times the cell, and the run moves and erases as one unit. | people often ask terminals for large text | Wave 3 |
| scripts and emoji | Syllable widths | The same Tamil syllable in two cells under `cluster-width = double`, and squeezed into one cell under `single`, with the cursor after it. | fbcon shapes no script; programs disagree on these widths, so the setting matters | today |
| scripts and emoji | A syllable shaped as one piece | A syllable that Unicode splits into several clusters, shaped once and drawn across all of its cells. | fbcon draws each code point alone | today |
| scripts and emoji | Right-to-left paragraphs | The bytes arrive in reading order, SCP 2 starts the paragraph at the right edge, and the cursor moves leftward. | fbcon draws everything left to right; people often ask for Arabic and Hebrew | today, in a build with `bidi` |
| scripts and emoji | Emoji sequences as one character | A family joined by zero-width joiners, a flag and a keycap, each taking two cells, with mode 2027 on. | fbcon draws no color glyph; people often ask for emoji | today |
| styles and modes | Reflow on resize | A long line rewraps when the columns change, in place of being cut. | people often ask terminals for it, and fbcon cuts the line | today |
| styles and modes | Synchronized output | A program sends one frame in several pieces inside mode 2026, and the display changes once, with no half-drawn frame. | full-screen programs often ask for it; fbcon draws each byte as it arrives | today |
| styles and modes | Ligatures | Under the option, a ligature such as `=>` spans the two cells it covers, and the cursor still moves one cell at a time. | people often ask terminals for ligatures | Wave 2 |
| color | Palette changes recolor the screen | A program changes palette color 4 with OSC 4, the text already on screen changes with it, and mode 2031 tells the program. A palette picture recolors too. | fbcon recolors without telling the program and has no pictures | today; the picture part this wave |
| lines and blocks | Box drawing across taller rows | A font set adds line spacing, and the box lines still join from row to row, because box drawing stretches over the whole row. | gaps between rows of box lines are a common complaint | today |
| pictures | A picture travels with its text | A picture scrolls with the lines it sits on, into the scrollback and back, and a later picture over it replaces only the cells it covers. | fbcon shows no pictures | today |
| pictures | Pictures inside other programs | A kitty picture placed through Unicode placeholder cells follows those cells when a program such as a multiplexer moves them. | people often ask for pictures inside tmux and editors | today |
| input and pointer | The kitty keyboard protocol | One key press reported with no flags, then with flag 1, then with flag 2 for its release, in the bytes the program reads. | editors such as Neovim ask for it; fbcon sends the legacy bytes only | today |
| input and pointer | Link hints | A chord labels each link on the screen with letters, and typing a label copies that link. | people often ask for keyboard link selection | Wave 2 |
| input and pointer | Copy from a program | A program over SSH sets the clipboard with OSC 52, and the text reaches vtium's clipboard. vtium refuses a program's request to read the clipboard. | people often ask for it over SSH and in tmux; fbcon has no clipboard | today |
| input and pointer | Prompt marks | The shell marks each prompt with OSC 133, and the user jumps from one command to the next in the scrollback. | people often ask terminals for it | today |
| input and pointer | Selection and paste | A drag selects text, the middle button pastes it, and Shift selects while the program tracks the mouse. | fbcon selection needs gpm, a separate service | today |
| displays and VTs | A display for each head, and the first rule that matches | Two displays and two keyboards, the head file's rules read top to bottom, and the first rule that matches each device placing it. The existing figures `concepts-heads-*.svg` already show this. | fbcon puts one console on every display | today |
| displays and VTs | The VT handover | vtium gives up the display and the input at a switch away and takes them back at a switch back. The existing figure `concepts-vt-handover.svg` already shows this. | it explains why vtium and a desktop share one machine safely | today |
| small machines | Glyphs made when they are needed | The font helper renders a glyph when its character first appears on the screen, so vtium never loads a whole outline font's glyphs at once. | fbcon loads its whole font at once; this keeps memory low on a small board | today |
- **The fonts scene.** A console draws in one font at a time, so `showcase-fonts` is four captures of the same scene. Before each, the script switches the console to that font's frit with OSC 50 and waits for the switch, as the acceptance pass does (ADR-1501 D6). `make showcase` crops each capture to the band the scene draws and stacks the four bands, at their own pixel size and unscaled, into one image. This is the one image `make showcase` composes, and its caption says it is four captures.
- **Only what vtium draws right.** A scene shows only what vtium draws correctly for a reader of that script or feature at the time of capture, and its caption says plainly what it shows. Until the bold and italic faces of outline fonts are built, no scene uses them. Arabic stays off the scripts screen until vtium draws right-to-left text in the order its reader reads it, and joins that screen in the same change that builds bidirectional text.
- **The size of the text.** The font size gives a grid of about 110 to 130 columns, so the text stays readable when a page shows the image at half its width.
- **Fonts.** Every font may be redistributed. Each one vtium does not carry in its own tree is pinned by URL and SHA-256, as the specimens pin theirs, reusing `tools/specimens/src/fonts.rs`'s pins where the two sets share a font, and carried into the guest on the run's disc, so each image names the exact version of each font. None comes from the guest's packages.

| Font | Version | License | Used for | Where it comes from |
|---|---|---|---|---|
| Iosevka Term | 34.9.1 | SIL Open Font License 1.1 | every scene's text, the hero included, and a band of the fonts scene | the project's release on GitHub, `PkgTTF-IosevkaTerm-34.9.1.zip`. Iosevka Term is the build of Iosevka its authors make for terminals, with arrows and symbols one cell wide. |
| Terminus | 4.49.1 | SIL Open Font License 1.1 | the PSF band of the fonts scene, `ter-v32n` (16x32 cells) | Arch Linux's `terminus-font` package in the archive snapshot tier 3 pins, which builds the PSF files from the BDF sources in the release |
| GNU Unifont | the one built into vtium | SIL Open Font License 1.1 (COPYING) | a band of the fonts scene, drawn at twice its size | vtium's own tree; nothing to fetch |
| JetBrains Mono | 2.304 | SIL Open Font License 1.1 | the second outline band of the fonts scene | the specimens' pin |
| Noto Sans CJK, Noto Sans Devanagari | the newest release when the work is built | SIL Open Font License 1.1 | the scripts scene, and fallback in the others | the Noto project's releases on GitHub |
| Noto Color Emoji | 2.051 | SIL Open Font License 1.1 | emoji | the specimens' pin |
| Symbols Nerd Font Mono | 3.4.0 | MIT | the prompt's symbols | the specimens' pin |

- **Nothing from other programs.** No scene shows another program's output, logo, artwork or photograph. Every byte and every picture comes from vtium's tree.
- **Not goldens.** The variant has no goldens, and its cases carry the status `capture`, which passes and judges nothing. A showcase image never decides whether vtium's output is right; the tiers do.
> Edited 2026-11-14: the showcase is sorted by category (`considered`). The next bullet read: "writes `docs/showcase/NAME.png` for each scene and `docs/showcase/README.md`, the showcase page. The page shows each image with its alt text and its caption, taken from the header comment of the scene's script, and ends with the build's commit, the date, the machine, and each font with its version, SHA-256 and license."

- **`make showcase`** builds the tree with `images`, runs the variant, and writes `docs/showcase/NAME.png` for each scene, the showcase page `docs/showcase/README.md`, and a page for each category that has scenes, as "The page" above describes. Each image's caption and alt text come from the header comment of the scene's script. The showcase page ends with the build's commit, the date, the machine, and each font with its version, SHA-256 and license. It also copies the two small-machine goldens the README shows today, `tools/tier3/goldens/2d-640x480-psf16/sgr.png` and `tools/tier3/goldens/2d-320x240-psf8/small-console.png`, into `docs/showcase/small/`, and records their source paths and SHA-256 on the page. It rewrites an image only when its pixels changed.

  > Note 2026-12-14: tier 3's baselines moved from `tools/tier3/goldens/` to `tools/tier3/baselines/`, so `make showcase` copies the two small-machine screens from `tools/tier3/baselines/2d-640x480-psf16/sgr.png` and `tools/tier3/baselines/2d-320x240-psf8/small-console.png`.

> Edited 2026-11-14: the steering session runs `make showcase` once per wave of work (`considered`). The next bullet was headed "Committed, and regenerated at each release", and its second sentence read: "Before a release is tagged, `make showcase` runs on `integration`, and the images that changed go in a commit of their own that names each one." Its last sentence read: "The maintainer reviews them in the pull request that takes the release to `main`, since they show vtium in public."

- **Committed, and made again once per wave and before each release.** Tier 3 does not run in vtium's CI, so the site's build cannot make the images, and they are committed. The steering session runs `make showcase` once per wave of work, on the wave's merged tree, and once more on `integration` before a release is tagged. After each run, the images and pages that changed go in a commit of their own that names each image. The maintainer reviews them in the pull request that takes the batch or the release to `main`, since they show vtium in public.

### D7: a video of vtium, later

A video or screen recording of vtium is a later how-to guide, "Record a VT", and nothing in this record builds it. On a real VT, ffmpeg's `kmsgrab` input reads the frame the display shows straight from KMS; it needs the `CAP_SYS_ADMIN` capability, so it runs as root, and its frames are copied to memory with ffmpeg's `hwdownload` filter and encoded to WebM for the site. The maintainer records on their own machine, and an agent never does, since the recording reads the display as root. Whether `kmsgrab` works inside tier 3's guest, where vtium draws into dumb buffers on `virtio-gpu`, is untested; if it does, recordings can come from the guest as the screenshots do.

> Note 2026-12-08: recordings now come from tier 3's guest, by another route than `kmsgrab`. `make demo-video` plays one of vtium-config's use cases on a real vtium console in the guest, with the case's checks. It captures the console's display through QEMU's `screendump`, as tier 3 captures its screenshots. It keeps one frame after each step, or frames at a fixed rate, and encodes them with ffmpeg as a WebM video with a poster image. Nobody records as root, so an agent can make a recording. The docs carry its first video, in the how-to guide on changing vtium's configuration: making a look and using it on the console. The how-to guide "Record a VT", for recordings on a real VT, is still unwritten.

### The maintainer's answers

The maintainer answered the record's questions on 2026-11-04 (`considered`):

1. **The readers:** Linux users new to vtium come first, as proposed.
2. **The builder:** Zensical from the start, pinned with hashes (D3, D5).
3. **The decision records:** published as the Decisions section, as proposed.
4. **The address:** `vtium.github.io/vtium`, as proposed.
5. **Arabic:** off the scripts screen until bidirectional text is built, as proposed.
6. **The showcase's font:** Iosevka, and a fonts scene that shows bitmap and outline fonts side by side (D6).
7. **Regenerating the showcase:** at each release, reviewed in the release's pull request, as proposed.
8. **Turning on Pages:** the maintainer sets the repository's Pages source to GitHub Actions, once, before the first deploy.

The maintainer decided two more points on 2026-11-14, in answer to the steering session's questions on the wave plan (`considered`):

9. **The showcase by category:** eight categories, each with a hero scene, in place of one long list, with the shell session as the front page's hero. Each scene states its category and whether it is a hero in its header (D6).
10. **The hero rule:** a card that draws something new adds a scene to its category or updates the category's hero. Cards do not run `make showcase`, and the steering session runs it once per wave (D6).

## C notes: the C reference's documentation

The C reference documented itself in its README and in two man pages written in DocBook, `docs/man/kmscon.1.xml.in` for the program and `docs/man/kmscon.conf.5.xml.in` for its configuration file, which its meson build turned into man pages. The fork added markdown notes under `docs/fork/` and a README beside each of its harnesses. It published no website.

## Where vtium departs from the C reference

- vtium publishes its documentation as a website, sorted by what the reader is doing.
- vtium has no man pages yet. Writing them is a decision of its own; `config.md`, which vtium generates from its key table, is where a man page for `vtium.conf` would be generated from.

> Note 2026-11-14: ADR-1507, proposed on this date, is that decision. It generates the man pages from the key table and from each command's own list of options, as `config.md` is generated.

## Consequences

### Positive

- A newcomer lands on a short page with a picture of what vtium draws, and a menu that tells them where to start: the tutorial that tries vtium on one VT.
- The fonts scene shows a reader, before they install anything, that vtium draws a console font and an outline font alike.
- Each page has one job, so a reader looking up a key or a configuration setting finds a table, and a reader following steps finds steps.
- Every broken link and anchor between pages fails a pull request's CI, and every page left out of the menu fails the gates, which catches the drift that moved files and renamed headings cause today unseen.
- The same files read on GitHub and on the site, and no page is copied.

### Negative

- Python, Zensical and its dependencies join vtium's toolchain for one job. Zensical is before its 1.0, so each change of its pin needs its own check of the built site, and a release that breaks the build holds the pin back until one builds.
- Python-Markdown, which Zensical uses, reads some markdown differently from GitHub: a list needs a blank line before it, and a list inside a list needs four spaces of indent. The strict build does not catch a list that renders wrong, so the work that builds the site reads every page on the built site once.
- Splitting `managing-vtium.md` and `heads.md` and shortening the README touches pages that other work changes at the same time, such as the work that adds the report command and the troubleshooting steps to `managing-vtium.md`. The split starts after that work lands.
- Each wave of work and each release adds a tier 3 run, a capture of every scene (the fonts scene takes four), a review of the images that moved, and git keeps every version of every image. The number of scenes grows as cards add them, so each run takes longer than the last (edited 2026-11-14, D6; it read "Each release adds a tier 3 run, eleven captures (four of them for the fonts scene), a review of them").
- A scene names its category in its own header, so a wrong or missing category shows up only when `ShowcaseTest` runs, in `make test-tools` (edited 2026-11-14, D6).
- Each behaviour figure is drawn by hand and kept true by its claim file. The claim file catches a symbol that goes away, but not a behaviour that changes while its symbols stay, so a card that changes a behaviour on the list also checks that behaviour's figure (edited 2026-11-14, D6).
- A page added to `docs/` must be added to the menu, or to `not_in_nav`, in the same change, or the menu test fails.

### Neutral

- The site shows `main`, so it describes the newest merged vtium, which may be ahead of the newest release; the home page says which release is the newest.
- The decision records appear on the site with the YAML at their top read as page metadata and hidden.
- `make docs` and `make docs-serve` join the Makefile; `make showcase` joins it beside `make specimens`. The root `Cargo.toml` lists `tools/site` as a workspace member, beside the other tools crates.
- The specimens stay what they are, the renderer's own drawing of vtium's test card at each display profile, and the showcase is a separate set of screens drawn on a VT.

## Alternatives Considered

- **Shorten the README and publish no site.** GitHub draws markdown already, so this costs nothing to build. Rejected: GitHub's view of a folder has no menu, no search and no order, so a newcomer still has to know which file to open, and the maintainer asked for a website.
- **mkdocs with Material for MkDocs, pinned.** This record's first proposal: mature, and the pair the maintainer first named. Rejected by the maintainer: Material receives no fixes after 2026-11-05, and MkDocs has had no release since 2024, so the site would start on a frozen toolchain and move later anyway.
- **`mkdocs.yml` as Zensical's configuration.** Zensical reads it, and it would keep MkDocs and ProperDocs, a continuation of MkDocs 1.6, able to build the site. Not chosen: the maintainer chose Zensical from the start, its own file is the form it documents, and the YAML form names functions with Python-only tags.
- **mdBook.** It is written in Rust, a single binary, and fits vtium's rule that its own tools are Rust. Not chosen: the maintainer named a generator of the mkdocs family, and mdBook's menu is a single sidebar with no tabs for the four modes; its link checking needs a plugin of its own. Zensical is a third-party build tool here, as QEMU is for tier 3, and the one check vtium adds to it, the menu test, is Rust.
- **Move the files into `tutorials/`, `how-to/`, `reference/` and `explanation/` folders.** Rejected: issues, commits and crates' READMEs cite the pages by path, and the menu already sorts them.
- **Showcase screens from tier 2 or the specimens.** Both draw vtium's renderer into memory, in CI or on any machine. Rejected for the showcase: the maintainer asked for vtium's own output on a VT, and tier 3 shows the console process, the kernel VT and the KMS display together. The specimens stay as the renderer's view.
- **The fonts scene as one capture, with each font in its own head or console.** A head shows one console at a time and one font in it, and a 1920x1080 display holds one head, so one capture cannot hold four fonts. Four captures stacked, each named on the image by vtium itself, show each font as vtium draws it.
- **Build the showcase in CI.** Rejected: tier 3 does not run in CI.
- **Screenshots from the maintainer's own monitor.** Real hardware, but neither repeatable nor scripted, and taking them reads the display as root. Kept for video (D7).
