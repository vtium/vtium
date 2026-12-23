# What VTium is

A Linux virtual terminal (VT) is a full-screen console you can switch to with Ctrl+Alt and a function key. vtium replaces getty, the program that usually provides the login prompt there. Once you log in, vtium renders your shell and applications directly on the display.

Programs can use 24-bit color, styled text, Unicode, and mouse input. With the `images` feature, vtium also displays sixel, kitty graphics, and iTerm2 inline images. See [Features](../features.md) and [Terminal modes](../modes.md).

These samples show the color palette, double-width Chinese, Japanese, and Korean text, and five underline styles.

![vtium's drawing of the palette: the 16 background colors, the 16 foreground colors on letter pairs, a ramp through the 256-color palette, and a 24-bit gradient from red to green.](../figures/concepts-screen-palette.png) ![vtium's drawing of double-width text: Japanese, Chinese and Korean, full-width Latin, narrow letters between wide characters, and wide text in bold and in reverse.](../figures/concepts-screen-cjk.png) ![vtium's drawing of underlines: single, double, curly, dotted and dashed, each in the text color and in a color of its own, then underlines on a background, in reverse and in bold.](../figures/concepts-screen-underline.png)

The samples come from the same renderer used by the [pixel tests](how-vtium-is-judged.md).

## Small machines first

The smallest build, *minspec*, can run on an ARM board with 512 MB of memory. It renders on the CPU using the kernel's KMS/DRM graphics interface or the older fbdev framebuffer. A GPU is optional.

A built-in bitmap font lets vtium display the login prompt immediately. A [font helper](fonts.md) handles additional bitmap and outline fonts. Larger builds can add image support, right-to-left text, and GPU rendering.

The two examples below fit the same shell session on different panels. At 320×240, an 8×8 font gives you 40 columns and 30 rows. At 640×480, an 8×16 font doubles the column count and keeps all 30 rows. See [The minspec build](../architecture.md#the-minspec-build) for the hardware targets.

![A shell session on a 320×240 display in an 8×8 font: a reversed title row, a wrapped command line, a box around styled words, the 16 colors, underline styles and a reversed status line, in 40 columns by 30 rows](../figures/concepts-screen-small-320x240.png)

![The same session on a 640×480 display in an 8×16 font, 80 columns by 30 rows, with a directory listing, four box styles, and 256-color and 24-bit color ramps](../figures/concepts-screen-small-640x480.png)
