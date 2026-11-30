# vtium-script-samples

This crate holds a few short sentences for each script that vtium-config's Fonts tab shows a sample card for, and the patterns that fill the Braille card. The Fonts tab shows the highlighted font's everyday characters first. A card follows for each script beyond Latin, Greek and Cyrillic that the font covers (ADR-1201 D4). It shows that script's sentences drawn in the font, one after another as running text, until its rows are full. A sentence that does not fit whole in the rows left is left out, and the card goes on with the next one that does. The sentences are keyed by the script names the font helper's description uses, the names in Unicode's Scripts.txt. Only vtium-config's previews read the crate. The console never links it.

Most sentences come from [Tatoeba](https://tatoeba.org), whose contributors release them under [CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/). That licence lets vtium copy and distribute a sentence, and asks that each copy name its author and carry the licence's address. `NOTICE` does both, with each sentence's Tatoeba id. A sentence that no openly licensed source supplied is written for vtium, under vtium's MIT licence, once the maintainer has accepted it, and is marked `written for vtium` in `src/samples.rs`. The crate's `license` field reads `MIT AND LicenseRef-CC-BY-2.0-FR`, because SPDX has no identifier for the French port of CC BY 2.0.

| Path | What it is |
|---|---|
| `src/lib.rs` | A sentence and its source, and the lookup by script. |
| `src/samples.rs` | Each script's sentences, and the Braille card's. |
| `src/samples/` | The sentences, a module for each part of the world: `west.rs`, `south.rs`, `southeast.rs` and `east.rs`. |
| `src/patterns.rs` | The Braille card's patterns, drawn in braille cells for the card's columns and rows: a sine curve, bars of rising height and a gradient of dot density. |
| `NOTICE` | Each sentence's source, author and licence. |

To add a script, find sentences with an open licence, and add them to a module of `src/samples/` and the script to `SAMPLES` in `src/samples.rs`. Then add each sentence's row to `NOTICE`, and its id and author to COPYING. A sentence added to a script goes the same way. The tests check `NOTICE` and COPYING against the data. If the font helper's list in `crates/vtium-font-helper/src/describe.rs` lacks the script, add its letters there. vtium-config-core's tests check that every script the list names beyond Latin, Greek and Cyrillic has a sentence here.
