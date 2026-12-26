# View ANSI art on a Linux console

A picture from an old bulletin board system (BBS) looks scrambled when you print its file with `cat`. The file holds text in code page 437, the character set of the IBM PC, while vtium reads what a program prints as UTF-8. The artist also relied on DOS, which started a new row as soon as column 80 was full.

`vt art` turns such a file into text and colors that vtium displays. It is one of the small tools in [vtium-tools](https://github.com/vtium/vtium-tools), which the usual [installation](install.md) brings.

```sh
vt art picture.ans
```

Scroll with the arrow keys and press q to return to the shell. The [guide in vtium-tools](https://github.com/vtium/vtium-tools#look-at-ansi-art) covers the other keys and the options, and shows how to make a small picture to try.

Debian and Ubuntu install the short name `vt` only when you ask for it. Without it, run `vtium-tools art picture.ans`.

Up to 0.1.0-alpha.18, the viewer was part of vtium's own source, as the program `vtium-ansi`.

## The font of a picture

The artists drew for the fonts of VGA and EGA graphics cards. While a picture is open on a vtium console, `vt art` asks vtium for a font set with the right one of those fonts. It puts your font back when you leave. vtium allows this while [`allow-font-ops`](config.md) is on, which is the default.

The font sets are optional, and vtium's packages do not hold them. [The vtium-tools README](https://github.com/vtium/vtium-tools#packaging) lists the four font sets and their fonts, and says where each file goes. If a font set is missing, the picture appears in the font you already use.

## When lines have gaps

A line that breaks between two columns usually means that vtium could not use the picture's own font. vtium draws only with [active fonts](fonts.md#active-fonts). Run `vtium config active` and check that the list names the four font files that start with `Px437_IBM`.
