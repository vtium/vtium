# 640x480-gray16 (simulated)

**A simulation of the panel's conversion, not vtium's output.** vtium draws this display as color; these screens are that drawing taken through the conversion the panel's Linux driver makes (v7.3): each pixel to gray8 by BT.601 luma, `(77r + 150g + 29b) / 256` (`drivers/gpu/drm/drm_format_internal.h:39-47`), then to the panel's levels as ssd130x's SSD132x path (`drivers/gpu/drm/solomon/ssd130x.c:968` and `:801-809`: gray8 >> 4, two 4-bit pixels a byte). Each level is drawn as the gray it is on a panel whose levels are evenly spaced. They judge nothing: `make specimens-check` reports a stale one apart from the specimens that judge vtium.

A 640×480 panel of 16 gray levels, as the SSD132x panels take: 640×480, gray16, simulated, drawn in `terminus` at 8×16, 80×30 cells, the card on 18 screens and vtium's message bars on one more, shown together in the collage.

![640x480-gray16](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 640×480, gray16, simulated | gray panel | 8×16 | 80×30 | `terminus`, a text font of the built-in look `default` [`terminus.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/terminus.vtfrit), with the look's [layers](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/default.stack), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png), [screen-17.png](screen-17.png), [screen-18.png](screen-18.png), [screen-19.png](screen-19.png) |

## Why this font

vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). The screens here are the color profile's drawing taken through the driver's arithmetic: a simulation of what the panel shows, not vtium's output. The font is the one a default install draws on the color profile at this size, for the same reasons. The card's gray bands show which levels survive the conversion.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: font-size=0 picks 16 pixels
# here, and vtium draws Terminus in 8x16 cells, as on the color
# profile. The panel converts.
font-size=0
```

With no font named, the console draws its built-in look `default`, which is compiled into vtium and reads no font set file. The specimens choose the look's font with the console's own code, and the screens here draw the glyphs that the font helper, vtium-font-helper, generates in the profile's character cell. It generates them from the fonts every vtium build installs, Cullet Mono, Terminus and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256. It copies Cullet Mono from `make cullet-mono` and Terminus from `make font-files`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is unapproved, and fails it once it is accepted.
