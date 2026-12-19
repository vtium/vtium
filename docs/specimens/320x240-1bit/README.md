# 320x240-1bit

A 1-bit 320×240 panel, such as an SSD130x OLED or a memory LCD: 320×240, 1-bit, drawn in `vtium-builtin` at 8×8, 40×30 cells, the card on 22 screens and vtium's message bars on two more, shown together in the collage.

![320x240-1bit](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 320×240, 1-bit | 1-bit | 8×8 | 40×30 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png), [screen-17.png](screen-17.png), [screen-18.png](screen-18.png), [screen-19.png](screen-19.png), [screen-20.png](screen-20.png), [screen-21.png](screen-21.png), [screen-22.png](screen-22.png), [screen-23.png](screen-23.png), [screen-24.png](screen-24.png) |

## Why this font

A 1-bit panel lights a pixel or does not, so a bitmap font, 1-bit already, draws on it exactly. On a default install, vtium draws the built-in font's 8×8 strike here, in the same 40×30 cells as the color profile, for the reasons that profile gives. vtium-render maps each cell's colors to lit or unlit by the cell, never by brightness, with polarity from the default background, and cuts every coverage at half. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). Colors show only where a cell's background differs from the default, dim draws as plain text, and the shades draw as ordered patterns.

## Configuration

[vtium.conf](vtium.conf):

```ini
# A panel the platform does not report as 1-bit takes the key.
# With no font named, vtium draws the built-in font's 8x8 strike here.
display-depth=1
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
