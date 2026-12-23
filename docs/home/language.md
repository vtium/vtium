# Escape sequences and protocols

When a shell prints a colored prompt, it sends a short instruction before the text to select a color. It sends another to restore the previous style or reset the attributes. These instructions are escape sequences. Editors use them to move the cursor, update one line, or clear the screen.

[Look up a sequence](../sequences/index.md) by its first bytes or by what the program does.

| Starts with | Reference | Example |
|---|---|---|
| A single byte | [Control characters](../sequences/index.md#control-characters) | Ring the bell with `BEL`. |
| `ESC` | [ESC sequences](../sequences/index.md#esc-sequences) | Save the cursor position with `ESC 7`. |
| `ESC [` | [CSI sequences](../sequences/index.md#csi-sequences) | Set text colors or move the cursor. |
| `ESC ]` | [OSC strings](../sequences/index.md#osc-strings) | Start a hyperlink with `OSC 8`. |
| `ESC P` | [DCS strings](../sequences/index.md#dcs-strings) | Request a setting or display a sixel image. |
| `ESC _` | [APC strings](../sequences/index.md#apc-strings) | Send an image with the kitty graphics protocol. |

## Try a color sequence

![A console screen of color swatches: the 6 by 6 by 6 color cube and the gray ramp of the 256-color palette, the 16 numbered standard colors, smooth gradients through every hue and from black to white, and nine rows of 16 swatches, one row for each of vtium's named palettes.](../showcase/color.png)

You can try this in a shell. The first sequence selects bold blue text and the second resets the attributes.

```sh
printf '\033[1;34mHello\033[0m\n'
```

See [Color examples](../showcase/color.md).

## How vtium interprets a sequence

A sequence can mean different things depending on the current terminal mode. For example, with mode 69 enabled, `CSI s` sets the left and right margins. The [modes reference](../modes.md) lists the switches vtium recognizes.

When a program asks for the cursor position, vtium replies with the coordinates it tracks. The [reply rule](security-and-system.md#the-reply-rule) keeps the program's own text out of that answer.

## What vtium aims to support

The main references are [xterm control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html) and the [DEC VT510 manual](https://vt100.net/docs/vt510-rm/contents.html). vtium supports rectangular edits, protected characters, and double-width and double-height lines in bitmap and outline fonts.

Applications can also use kitty graphics and keyboard input, OSC 8 links, OSC 133 prompt marks, OSC 52 copy, synchronized output, and resize reports. For kitty text sizing, vtium scales existing glyphs. Rendering outlines directly at the requested size remains [open work](https://github.com/vtium/vtium/issues/60). See [Terminal features](../features.md#the-terminal).
