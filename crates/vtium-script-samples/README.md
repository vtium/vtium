# vtium-script-samples

This crate holds one short sentence for each script that vtium-config's Fonts tab shows a sample card for. The Fonts tab shows the highlighted font's everyday characters first. A card follows for each script beyond Latin, Greek and Cyrillic that the font covers, with that script's sentence drawn in the font (ADR-1201 D4). The sentences are keyed by the script names the font helper's description uses, the names in Unicode's Scripts.txt. Only vtium-config's previews read the crate. The console never links it.

Most sentences come from [Tatoeba](https://tatoeba.org), whose contributors release them under [CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/). That licence lets vtium copy and distribute a sentence, and asks that each copy name its author and carry the licence's address. `NOTICE` does both, with each sentence's Tatoeba id. A sentence that no openly licensed source supplied is written for vtium, under vtium's MIT licence, and is marked `provisional: written for vtium` in `src/samples.rs` until the maintainer has reviewed it. The crate's `license` field reads `MIT AND LicenseRef-CC-BY-2.0-FR`, because SPDX has no identifier for the French port of CC BY 2.0.

| Path | What it is |
|---|---|
| `src/lib.rs` | A sentence and its source, and the lookup by script. |
| `src/samples.rs` | The sentences. |
| `NOTICE` | Each sentence's source, author and licence. |

To add a script, find a sentence with an open licence, and add it to `src/samples.rs` and its row to `NOTICE` and to COPYING. If the font helper's list in `crates/vtium-font-helper/src/describe.rs` lacks the script, add its letters there. vtium-config-core's tests check that every script the list names beyond Latin, Greek and Cyrillic has a sentence here.
