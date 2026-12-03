# 640x480-gray16 (simulated)

**A simulation of the panel's conversion, not vtium's output.** vtium draws this display as color; these screens are that drawing taken through the conversion the panel's Linux driver makes (v7.3): each pixel to gray8 by BT.601 luma, `(77r + 150g + 29b) / 256` (`drivers/gpu/drm/drm_format_internal.h:39-47`), then to the panel's levels as ssd130x's SSD132x path (`drivers/gpu/drm/solomon/ssd130x.c:968` and `:801-809`: gray8 >> 4, two 4-bit pixels a byte). Each level is drawn as the gray it is on a panel whose levels are evenly spaced. They judge nothing: `make specimens-check` reports a stale one apart from the specimens that judge vtium.

A 640×480 panel of 16 gray levels, as the SSD132x panels take: 640×480, gray16, simulated, drawn in `cullet-mono` at 7×16, 91×30 cells, the card on 3 screens and vtium's message bars on one more, shown together in the collage.

![640x480-gray16](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 640×480, gray16, simulated | gray panel | 7×16 | 91×30 | `cullet-mono`, the default font set [`console/cullet-mono.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-config/frits/console/cullet-mono.vtfrit), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png) |

## Why this font

vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). The screens here are the color profile's drawing taken through the driver's arithmetic: a simulation of what the panel shows, not vtium's output. The font is the one a default install draws on the color profile at this size, for the same reasons. The card's gray bands show which levels survive the conversion.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: vtium draws the default
# font set cullet-mono, and font-size=0 picks 16 pixels here. The
# panel converts.
font-size=0
```

With no font named, the console loads the font set cullet-mono from vtium's catalog. The screens here draw the glyphs that the font helper, vtium-config, generates in the profile's character cell. It generates them from the font set and from the fonts every vtium build installs, Cullet Mono and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256, and copies Cullet Mono from `make cullet-mono`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is provisional, and fails it once it is accepted.
