<!-- tools/tier3/showcase.sh writes this page from tier 3's showcase run. Change the scenes in tools/tier3/guest/screens/ or the figures in docs/figures/ and run it again; an edit here is lost. -->

# Scripts and emoji

These screens and figures are part of [vtium's showcase](README.md), which says how they are made.

![A console screen with three rows of syllables on colored tiles, in Tamil, Hindi and Kannada, the tiles one or two cells wide; two rows of Kannada and Tamil conjuncts, each drawn as one joined shape across tiles of alternating shades; and a sentence in Tamil and one in Kannada, each beside the name of its language.](syllables.png)

vtium draws the syllables of South Asian scripts whole. The upper rows show how many character cells each syllable takes, on a colored tile as wide as its cells. A syllable with a vowel sign that takes space of its own, such as Tamil கொ or Hindi का, takes two cells, as the shell's line editor counts it. Unicode splits text into clusters, the units a terminal normally gives one cell each. In the lower rows, each Kannada and Tamil conjunct, consonants joined into one shape, spans several clusters, each on a shade of its own. vtium keeps those cells and shapes the syllable once, so the joined form stretches across them. The examples include ra written under ka, ra written as a mark after ka, and five consonants stacked in one syllable. Under them is the first sentence of the Universal Declaration of Human Rights, in Tamil and in Kannada.

![Four test cases side by side in two columns, each under a yellow title: letters with combining marks beside precomposed ones; CJK and Hangul two cells each; emoji in five skin tones, families, flags and keycaps; and samples of text in many scripts after their UTF-8 bytes, Hebrew and Arabic running right to left.](emoji.png)

vtium draws color emoji from Noto Color Emoji two cells wide. It draws the sequences that join several emoji into one picture as one: skin tones, people joined by zero-width joiners, flags and keycaps. It draws CJK and Hangul two cells wide, and each combining mark on its letter. This screen is a run view of the test cases of vtium's test repository that check them, each under its title in yellow.

![A console screen listing the first sentence of the Universal Declaration of Human Rights under the English sentence, each beside the name of its language: Chinese, Japanese and Korean; Thai and Vietnamese; Hindi and Bengali; Arabic and Hebrew, whose lines run from the right edge, the language's name at the right; a Hebrew line from the right edge holding the Latin name vtium 0.1, and an English sentence quoting Hebrew words and the number 1; Amharic, Armenian and Georgian; then French, German, Polish, Greek and Russian.](scripts.png)

vtium draws the world's scripts. Each line is the first sentence of the Universal Declaration of Human Rights, beside the name of its language. Chinese, Japanese and Korean are two cells wide. Thai stacks its vowel and tone marks above and below its letters. Hindi and Bengali join their consonants and place each vowel sign before, after, above or below its letter. Arabic and Hebrew run right to left: each of those two lines starts at the right edge, and the Arabic letters join into words. Two lines mix the directions in one paragraph. A Hebrew line carries the Latin name vtium and a version number, which read left to right inside it. An English sentence quotes Hebrew with a number, which read right to left inside it. Amharic is written in the Ethiopic script, and Armenian, Georgian, Latin, Greek and Cyrillic carry their own letters and accents.

## How it behaves

![Four numbered panels, each a row of sixteen cells. 1: after SCP 2 the cursor waits in the rightmost cell. 2: the Hebrew letter shin stands in the rightmost cell and the cursor is to its left. 3: the word shalom fills the four rightmost cells, read from the right, and the cursor is to its left. 4: vtium 0.1 stands to the left of shalom, reading left to right, and the cursor is near the left edge.](../figures/showcase-rtl-paragraphs.svg)

In a build with right-to-left support, a program starts a right-to-left paragraph with SCP 2 and then writes its text in the order it is read. vtium draws the paragraph from the right edge. Each letter lands to the left of the one before, and the cursor moves leftward with them. A run of Latin letters and digits inside the paragraph still reads left to right.

