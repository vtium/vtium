# 1366x768

A common laptop panel: 1366×768, 24-bit color, drawn in `vtium-builtin` at 8×16, 170×48 cells, the card on 2 screens and vtium's message bars on one more, shown together in the collage.

![1366x768](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 1366×768, 24-bit color | order unknown | 8×16 | 170×48 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png) |

## Why this font

With `font-size=0`, vtium asks for 19 pixels here. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). A bitmap font draws at the largest whole multiple of its own height that fits. See [the issue that steps a font through its sizes](https://github.com/vtium/vtium/issues/126). So the built-in font's 8×16 strike draws at 16 pixels, which gives 170×48 cells. Every character outside the built-in font, emoji and Nerd Font symbols among them, draws as a hollow box. The outline profiles draw them from the font set jetbrains-mono.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults: font-size=0 asks 19 pixels here, and the built-in
# font draws at 16, the largest whole multiple of its 8x16 strike.
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
