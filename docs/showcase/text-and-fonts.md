<!-- tools/tier3/showcase.sh writes this page from tier 3's showcase run. Change the scenes in tools/tier3/guest/screens/ or the figures in docs/figures/ and run it again; an edit here is lost. -->

# Text and fonts

These screens are part of [vtium's showcase](README.md), which says how they are made.

![A test case under a yellow title: lines of text twice as wide, a line twice as tall over two rows, rulers of digits and rows of E twice as wide over the same at normal size and ending in the same column, an X at the screen's right edge, and the line sizes as vttest draws them.](double-size.png)

vtium draws lines of double size when a program asks for them with ESC # 3 to 6. A line twice as wide holds half as many characters, and a line twice as tall takes two rows, one for each half. vtium's font helper renders each doubled character of Iosevka Term from its outline at twice its size, so the large letters stay as smooth as the small ones. This screen is the test case of vtium's test repository that checks them. It runs alone, because a line of double size takes its whole row.

![Four horizontal bands on a black background, each naming its font, Iosevka Term, Terminus, GNU Unifont and JetBrains Mono, then showing in that font the same pangrams, digits and symbols, accented, Greek and Cyrillic letters, a line of styles (italic, struck, curly underlined, E = mc² and H₂O in raised and lowered text, and dim), and a line of box drawing and block elements.](fonts.png)

vtium draws any bitmap or outline font that a font set file (a frit) names. These four bands are four captures of the same screen, each in one font and starting with its name and kind. Iosevka Term and JetBrains Mono are outline fonts, which vtium scales to the cell and antialiases. Terminus is a PSF console font, and vtium draws it as a bitmap of whole pixels. GNU Unifont, which vtium carries, is a bitmap font too, drawn at twice its size. Each band's styles line shows italic, strike, a curly underline, raised and lowered text at two thirds of the size, and dim. Where a font has no italic face, vtium slants the letters itself, in whole pixels in the two bitmap fonts. [Choose a font](../fonts.md) shows how to choose your own.

![A console screen of shell prompts made of colored segments, blue, gray and green, each ending in a solid arrow exactly as tall as the segment, with a house, folder and branch icon inside the segments. Below them, a list of folders and files, each with its own icon, the words café, naïve and São Paulo written with combining marks, and a box of light lines around them that joins from row to row.](glyph-fit.png)

vtium merges a symbol font behind the text font and fits its symbols to the text font's character cell. Symbols Nerd Font Mono's Powerline separators run from the top of each row to its bottom, so the colored segments of a prompt join them. Its icons stand in the middle of their cells beside Iosevka Term's letters. Letters with combining marks and a box of lines that vtium draws itself share the rows.

![A console screen in a smooth monospaced font with a short program in colored text. Its arrows, comparison signs, equality signs and logical operators are drawn as single joined symbols, such as a solid arrow for ->, a crossed equals sign for != and a long triple bar for ===. Under the program, a row of column numbers lines up with the code above it, and a last line shows the same operators with each character in a different color, drawn as separate characters.](ligatures.png)

With font-ligatures on, vtium draws a programming font's ligatures: Iosevka Term joins operators such as ->, =>, !=, ===, <= and && into one shape across the character cells of their characters. Each character keeps its own cell, so the columns under the code count one for each character, and the cursor, selection and copying still reach every character. A run of symbols in two colors draws its characters apart.

