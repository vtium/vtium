# Fonts and writing systems

If you like your programming font but it lacks Arabic letters, you can add an Arabic font to the same font set. Keep the typeface you use for code and choose separate fonts for scripts, symbols, and emoji. You can mix bitmap and outline fonts.

![A console screen listing the first sentence of the Universal Declaration of Human Rights under the English sentence, each beside the name of its language: Chinese, Japanese and Korean; Thai and Vietnamese; Hindi and Bengali; Arabic and Hebrew, whose lines run from the right edge, the language's name at the right; a Hebrew line from the right edge holding the Latin name vtium 0.1, and an English sentence quoting Hebrew words and the number 1; Amharic, Armenian and Georgian; then French, German, Polish, Greek and Russian.](../showcase/scripts.png)

In this [multilingual example](../showcase/scripts-and-emoji.md), the Hebrew and Arabic lines run from the right. The Latin name and numbers inside the Hebrew line still read from left to right.

## Fonts

Open **Fonts** in `vtium config tui` and browse by writing system to find a font for the characters you need. Activate it, then open **Looks** and edit the font set your look uses. See [Choose a font](../fonts.md) and [Fonts for other scripts](../fonts-for-scripts.md).

A font set lets you choose regular, bold, italic, and bold italic faces. The built-in font keeps the console usable even if a font file is missing. vtium can also render box borders, block elements, and Braille patterns across cell boundaries.

## How text fits the grid

vtium groups letters with their accents and other combining marks into [grapheme clusters](https://www.unicode.org/reports/tr29/). A cluster takes one or two cells. A wide character such as 水 takes two. The font helper uses HarfRust to shape scripts such as Devanagari and Tamil. vtium joins Arabic letters and uses the [Unicode bidirectional algorithm](https://www.unicode.org/reports/tr9/) to order mixed text.

Programming ligatures can combine `->` or `!=` into one symbol without changing the underlying text. Set `font-ligatures = off` to see each character separately. See [Supported fonts](../features.md#fonts) and [Configuration keys](../config.md).
