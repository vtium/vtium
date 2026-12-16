# 320x240-gray16 (simulated)

**A simulation of the panel's conversion, not vtium's output.** vtium draws this display as color; these screens are that drawing taken through the conversion the panel's Linux driver makes (v7.3): each pixel to gray8 by BT.601 luma, `(77r + 150g + 29b) / 256` (`drivers/gpu/drm/drm_format_internal.h:39-47`), then to the panel's levels as ssd130x's SSD132x path (`drivers/gpu/drm/solomon/ssd130x.c:968` and `:801-809`: gray8 >> 4, two 4-bit pixels a byte). Each level is drawn as the gray it is on a panel whose levels are evenly spaced. They judge nothing: `make specimens-check` reports a stale one apart from the specimens that judge vtium.

A 320×240 panel of 16 gray levels, as the SSD132x panels take: 320×240, gray16, simulated, drawn in `vtium-builtin` at 8×8, 40×30 cells, the card on 22 screens and vtium's message bars on two more, shown together in the collage.

![320x240-gray16](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 320×240, gray16, simulated | gray panel | 8×8 | 40×30 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png), [screen-17.png](screen-17.png), [screen-18.png](screen-18.png), [screen-19.png](screen-19.png), [screen-20.png](screen-20.png), [screen-21.png](screen-21.png), [screen-22.png](screen-22.png), [screen-23.png](screen-23.png), [screen-24.png](screen-24.png) |

## Why this font

vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). The screens here are the color profile's drawing taken through the driver's arithmetic: a simulation of what the panel shows, not vtium's output. The font is the one a default install draws on the color profile at this size, for the same reasons. The card's gray bands show which levels survive the conversion.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: font-size=0 picks 8 pixels
# here, and on so small a display vtium draws the built-in font's
# 8x8 strike in place of the look default's fonts. The panel converts.
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
