# 320x240

minspec's display floor, a 320×240 SPI panel: 320×240, 24-bit color, drawn in `vtium-builtin` at 8×8, 40×30 cells, the card on 22 screens and vtium's message bars on two more, shown together in the collage.

![320x240](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 320×240, 24-bit color | small color LCD | 8×8 | 40×30 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png), [screen-17.png](screen-17.png), [screen-18.png](screen-18.png), [screen-19.png](screen-19.png), [screen-20.png](screen-20.png), [screen-21.png](screen-21.png), [screen-22.png](screen-22.png), [screen-23.png](screen-23.png), [screen-24.png](screen-24.png) |

## Why this font

This is what vtium draws here on a default install, with nothing configured. vtium's package installs Cullet Mono, Terminus and GNU Unifont. With no font or look named, vtium draws its built-in look `default`, whose fonts are Cullet Mono, then Terminus, then its built-in font. But 16-pixel cells would leave this display fewer than 80×25 of them. So `font-size=0` takes 8-pixel rows, and vtium draws its built-in font's 8×8 strike, cut from Unscii-8, in place of the look's fonts. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118) and [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). That gives 40 columns to 320 pixels, the most text such a display holds at a size a person can still read. GNU Unifont's glyphs are 8×16 and 16×16, too tall for an 8×8 cell, so Unifont draws nothing here. The built-in font holds printable ASCII, Latin-1, box drawing, blocks and IBM code page 437, and nothing else. So every other character, CJK, Hangul, emoji and the private-use symbols among them, draws as a hollow box as wide as its cells. A bitmap font for CJK and Hangul in cells under 16 pixels would draw them here. See [the survey of small CJK fonts](https://github.com/vtium/vtium/issues/486).

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: font-size=0 picks 8 pixels
# here, and on so small a display vtium draws the built-in font's
# 8x8 strike in place of the look default's fonts.
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
