# vtium-script-samples

This crate supplies text for the Fonts and Looks tabs of vtium-config. Use `terminal()` for a common sample across fonts, `attribute()` to compare a feature such as spacing, and `alphabet()` for a writing system. The font helper reports which characters the font covers. The caller chooses the sample and renders the text. The console never links this crate.

The script cards can also show running text. The function `of()` finds the sentences for a script by its name in Unicode's Scripts.txt. The Braille card has patterns to fill its remaining rows.

Most sentences come from [Tatoeba](https://tatoeba.org), whose contributors release them under [CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/). That licence lets vtium copy and distribute a sentence, and asks that each copy name its author and carry the licence's address. `NOTICE` does both, with each sentence's Tatoeba id. A sentence that no openly licensed source supplied is written for vtium, under vtium's MIT licence, once the maintainer has accepted it, and is marked `written for vtium` in `src/samples.rs`. The crate's `license` field reads `MIT AND LicenseRef-CC-BY-2.0-FR`, because SPDX has no identifier for the French port of CC BY 2.0.

| Path | What it is |
|---|---|
| `src/lib.rs` | A sentence and its source, and the lookup by script. |
| `src/samples/specimen.rs` | Terminal text, examples for each font property, and sample alphabets. |
| `src/samples.rs` | Each script's sentences, and the Braille card's. |
| `src/samples/` | The sentences, a module for each part of the world: `west.rs`, `south.rs`, `southeast.rs` and `east.rs`. |
| `src/patterns.rs` | The Braille card's patterns, drawn in braille cells for the card's columns and rows: a sine curve, bars of rising height and a gradient of dot density. |
| `NOTICE` | Each sentence's source, author and licence. |

To add a script, find sentences with an open licence, and add them to a module of `src/samples/` and the script to `SAMPLES` in `src/samples.rs`. Then add each sentence's row to `NOTICE`, and its id and author to COPYING. A sentence added to a script goes the same way. The tests check `NOTICE` and COPYING against the data. If the font helper's list in `crates/vtium-font-helper/src/describe.rs` lacks the script, add its letters there. vtium-config-core's tests check that every script the list names beyond Latin, Greek and Cyrillic has a sentence here.
