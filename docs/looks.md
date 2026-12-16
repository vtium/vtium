# Vtlook files

A vtlook (a file of frame filters) chooses the filters a head applies to its picture. A frame filter changes the finished picture before the display shows it, such as a color correction or an amber tint. This page describes the file: where it lives, its syntax, its display requirements, the built-in vtlook, and the errors vtium reports.

vtium has six color filters, which change the color of each pixel: `gamma`, `contrast`, `tint`, `color-blind`, `cube`, which reads a color table from a file, and `levels`. Spatial filters, which read the pixels around each pixel, are shader files: vtium ships `scanlines`, `sharpen`, `mask`, `curvature` and `glow`. See [Spatial filters](#spatial-filters) for which drawing path draws each one, and [the frame filters issue](https://github.com/vtium/vtium/issues/219) for the filters still to come.

vtium draws a vtlook only in a build with the `filters` feature. The `vtium` and `vtium-git` packages build it from 0.1.0-alpha.10 on, and the minspec builds leave it out. `vtium --version` names `filters` on its `features` line when the build has it. See [An effect that does not apply](troubleshooting.md#an-effect-that-does-not-apply) for what a build without it does.

## Where a vtlook lives

A vtlook is a file named `NAME.vtlook`. vtium looks for it first in `/etc/vtium/looks`, which holds your own vtlooks, and then in `/usr/share/vtium/looks`, which holds the [presets](#preset-vtlooks) that come with vtium. The name has 1 to 64 of the characters `A-Z a-z 0-9 . _ + -`. vtium reads the file only when root owns it, and when neither its group nor other users can write it or a folder above it. vtium applies the same rule to vtium.conf.

You choose a vtlook in vtium.conf. A `[look NAME]` section names its vtlook with `vtlook = NAME`. The top-level `vtlook` key sets the vtlook of every look that names none. With neither, a head draws the built-in vtlook, `default`.

```ini
# /etc/vtium/vtium.conf
vtlook = calibrated
version = 1

[look big]
font-size = 14
vtlook = amber
```

Here the heads that use the look `big` take the vtlook `amber`. Every other head takes `calibrated`.

## The syntax

A vtlook uses the syntax of vtium.conf's sections. A `#` starts a comment, each setting is a `key = value` line, and a section starts with a heading in brackets. The file starts with `version = 1`, before its first section.

```vtlook
# /etc/vtium/looks/desk.vtlook: for 24-bit displays of at least 1280x720.
version = 1

[requires]
min-depth = 24
min-size = 1280x720
```

A vtlook holds at most one `[requires]` section, and at most 32 sections in all. The file holds at most 64 KiB. Each other section names a filter as `[LAYER FILTER]`, where the layer is `color` or `spatial`. The lines of a filter's section set its parameters, and a parameter you leave out takes its default. A vtlook names each filter at most once.

## Color filters

A color filter changes each pixel's color using that color alone. vtium merges a vtlook's color filters into one color table, applying them in the order of their sections. Each pixel then costs one lookup in the table, however many filters the vtlook holds. The table reaches everything on the display: the text, the border, the mouse pointer and vtium's own notices. vtium draws the mouse pointer into the picture on every display, so the filters change the pointer too.

| Filter | Parameters, with their defaults | What it does |
|---|---|---|
| `gamma` | `gamma`, 0.5 to 2, default 1 | Raises each channel to the power 1 / gamma. Above 1 it lightens the middle tones, and below 1 it darkens them. |
| `contrast` | `contrast`, 0 to 2, default 1; `brightness`, -0.5 to 0.5, default 0 | Multiplies each channel's distance from middle gray by `contrast`, then adds `brightness`. |
| `tint` | `color`, `r,g,b`, default 255,176,0; `amount`, 0 to 1, default 1; `floor`, 0 to 1, default 0 | Moves each pixel toward its gray times `color`. At an amount of 1 the screen shows only shades of the color, like a single-color phosphor. `floor` lifts every gray above black to at least the floor before the color applies, so dark colors stay visible. |
| `color-blind` | `kind`, `protanopia`, `deuteranopia` or `tritanopia`, default `deuteranopia`; `mode`, `simulate` or `correct`, default `correct`; `amount`, 0 to 1, default 1 | `simulate` shows the screen as a viewer with that color vision deficiency sees it. `correct` moves the differences such a viewer cannot see into colors they can. `amount` mixes the result with the original. |
| `cube` | `file`, the name of a `.cube` file in `/etc/vtium/looks`, with no path and no default | Maps each color through the table in the file. See [Color tables from .cube files](#color-tables-from-cube-files). |
| `levels` | `black`, `r,g,b`, default 0,0,0; `white`, `r,g,b`, default 255,255,255 | Maps black to `black` and white to `white`, and every color between them on a straight line, each channel on its own. A `white` below full white lowers the brightest colors without turning the screen toward one color, so the colors stay apart. |

This vtlook gives the screen the look of an amber monitor with a little more contrast:

```vtlook
# /etc/vtium/looks/amber.vtlook: an amber phosphor.
version = 1

[color tint]
color = 255,176,0
amount = 1.0

[color contrast]
contrast = 1.15
brightness = 0.0
```

Under a tint, each color shows only how light it is. Blue is the darkest of the three primaries, so blue text on a black background can be hard to see. The tint's `floor` lifts every color above black, while black stays black and white keeps the full color. Each gray rises to `floor + gray × (1 − floor)`, so the colors keep their order. With a floor of 0.3, the default palette's blue goes from about 27,19,0 to about 95,66,0 under amber:

```vtlook
# /etc/vtium/looks/amber-lifted.vtlook: an amber phosphor with dark colors lifted.
version = 1

[color tint]
color = 255,176,0
floor = 0.3
```

The floor lifts every color except exact black. Under a palette whose background is a dark gray, the background rises along with the dark text, so leave the floor at 0 there.

This one corrects the screen for a viewer with protanopia, and darkens the middle tones a little:

```vtlook
# /etc/vtium/looks/red-weak.vtlook
version = 1

[color color-blind]
kind = protanopia
mode = correct

[color gamma]
gamma = 0.9
```

This one warms the screen for night work. Red keeps its full strength, while green and blue lower to 180 and 110 of 255, so white becomes a warm white and black stays black:

```vtlook
# /etc/vtium/looks/warm.vtlook: a warm night light.
version = 1

[color levels]
white = 255,180,110
```

The table holds 33 steps in each of red, green and blue, and vtium blends between them. A filter that bends hard near black, such as a gamma of 2, can be off by a few levels in the darkest tones.

## Spatial filters

A spatial filter reads the pixels around each pixel, as scanlines or sharpening do. Each one is a shader file, `NAME.vtshader`, which vtium looks for first in `/etc/vtium/shaders` and then in `/usr/share/vtium/shaders`. vtium reads a shader only while it is active, as [Active resources](concepts/resources.md) describes, and a fresh install activates the seven shaders vtium ships. A vtlook names a filter in a `[spatial FILTER]` section. vtium checks the section's values against the parameters that the shader file's header declares. It runs the filters in the order of their sections, before it turns the picture for a rotated display.

A spatial filter can also be a shader written for Ghostty's `custom-shader`, a `NAME.glsl` file that vtium runs as its author wrote it, on the GPU path. See [Use a shader written for Ghostty](ghostty-shaders.md).

vtium has two drawing paths. The GPU path draws every spatial filter. The CPU path draws only `scanlines` and `mask`, because each reads only the pixel it writes, and only from the shader files vtium ships. A head on the CPU path draws the vtlook's color filters and those two, and leaves the other spatial filters out. vtium logs that once for the head:

```text
vtlook crt (/usr/share/vtium/looks/crt.vtlook): display group console draws the vtlook without the spatial filters curvature and glow. The CPU path does not draw these filters
```

| Filter | Parameters, with their defaults | What it does | Drawn on |
|---|---|---|---|
| `scanlines` | `period`, 2 to 8, default 3; `strength`, 0 to 1, default 0.3 | Darkens the last row of every `period` rows of the picture by `strength`. | both paths |
| `sharpen` | `amount`, 0 to 2, default 0.5 | Sharpens edges against the four nearest pixels. | the GPU path |
| `mask` | `kind`, `grille`, `grille-lite`, `slot` or `shadow`, default `grille`; `strength`, 0 to 1, default 0.3; `size`, 1 to 4, default 1 | Multiplies the picture by a CRT's phosphor pattern. | both paths |
| `curvature` | `horizontal`, 0 to 0.1, default 0.031; `vertical`, 0 to 0.1, default 0.042; `vignette`, 0 to 1, default 0.25 | Bends the picture as a CRT's glass did, and darkens its corners. | the GPU path |
| `glow` | `strength`, 0 to 1, default 0.3; `radius`, 1 to 16, default 4; `threshold`, 0 to 1, default 0.5 | Spreads light from bright pixels onto their neighbors, as a CRT's phosphor glowed. | the GPU path |
| `afterglow` | `decay`, 0 to 0.95, default 0.6 | Keeps each lit pixel glowing for a few frames after it goes dark, as a CRT's phosphor did. Each frame keeps `decay` of the light. See [Animated vtlooks](#animated-vtlooks). | the GPU path |
| `roll` | `period`, 2 to 60, default 8; `height`, 0.02 to 0.5, default 0.1; `strength`, 0 to 0.5, default 0.06 | Rolls a faint bright bar down the screen once every `period` seconds. The bar covers `height` of the screen and brightens it by up to `strength`. See [Animated vtlooks](#animated-vtlooks). | the GPU path |

This vtlook tints the screen amber and adds scanlines, and both paths draw all of it:

```vtlook
# /etc/vtium/looks/amber-lines.vtlook: an amber phosphor with scanlines.
version = 1

[spatial scanlines]
period = 3

[color tint]
color = 255,176,0
```

vtium also declares a filter named `crt`, with the parameters `pitch-x` and `pitch-y`, each 1 to 8, for a port of a CRT shader that may come later. vtium ships no shader file for it. The `crt` preset is a different thing: a vtlook that joins `scanlines`, `curvature`, `glow` and `mask`. A vtlook can still name the `crt` filter. vtium then reads the section, checks its values, and draws the rest of the vtlook without it. The same happens to any filter vtium declares while no folder holds a shader file of its name. vtium logs one line for the head, and `vtium check-config` prints a note for each such filter:

```text
vtlook old-crt (/etc/vtium/looks/old-crt.vtlook): display group console renders the vtlook without crt because this filter is not implemented yet
```

A section that names neither a filter vtium declares nor an active shader file is an error of the vtlook. So is a section whose shader file is installed but not active: the error names the file and the command that activates it, `vtium-config activate FILE --install`. vtium-config's Effects tab lists every filter in its Filters group, marked with the paths that draw it, and marks a declared filter with no shader file `no file`.

## Color tables from .cube files

Color grading and calibration tools save their corrections as `.cube` files, in the format of Adobe's Cube LUT Specification 1.0. The `cube` filter applies such a file. Name the file in the filter's `file` parameter:

```vtlook
# /etc/vtium/looks/film.vtlook: a warm grade, then an amber phosphor.
version = 1

[color cube]
file = warm.cube

[color tint]
color = 255,176,0
```

The file lives in `/etc/vtium/looks`, beside your vtlooks, and holds at most 16 MiB. vtium uses a `.cube` file only while it is active, which means that `/etc/vtium/batch.conf` lists its full path. The file must also pass the rule that vtium applies to every file it uses as a resource. Root owns the file and each folder above it, and neither the group nor other users can write any of them. No symbolic link lies on the path, and the file sits on a filesystem that is mounted at boot and stays mounted. vtium treats a file that fails either check as missing, so the vtlook fails and its heads draw the built-in vtlook. vtium reads `batch.conf` again each time a session ends, and when the list changed, it reads the head's vtlook and its `.cube` file again before the next login. So a `.cube` file you activate or deactivate takes effect at the next login.

To use a `.cube` file that you downloaded, copy it into `/etc/vtium/looks` as root, then activate it. `install` gives the copy root as its owner and mode 0644, so it passes the rule:

```
# install -D -m 644 -t /etc/vtium/looks warm.cube
$ vtium config activate /etc/vtium/looks/warm.cube --install
```

Then name the file in a vtlook's `cube` filter, as above, and name that vtlook in a look. vtium-config's Effects tab activates a color map too, with Space. The color map takes effect at the next login. A change to which vtlook a look names takes effect when vtium next starts on the VT.

A `.cube` file is text. Keyword lines come first, and each keyword appears at most once:

- `TITLE "text"` names the table, and is optional.
- `LUT_3D_SIZE N` makes a 3D table of N entries a side, with N from 2 to 65.
- `LUT_1D_SIZE N` makes a 1D table of N entries, with N from 2 to 4096. A file holds exactly one of the two sizes.
- `DOMAIN_MIN 0 0 0` and `DOMAIN_MAX 1 1 1` are optional, and vtium reads them only at those values.

Data lines follow, each three numbers for red, green and blue, separated by spaces or tabs. A number is a decimal with an optional sign and an optional exponent, such as `0.5`, `-0.01` or `1e-3`. vtium treats a value below 0 as 0 and one above 1 as 1. A line that starts with `#` is a comment, and vtium skips blank lines. Lines end in LF or CRLF.

A 3D table of N a side has N × N × N data lines, one for each input color whose channels are whole steps of 1 / (N − 1). Red changes fastest, then green, then blue. The smallest identity table maps each corner of the color cube to itself:

```cube
# identity.cube: every color to itself.
TITLE "identity"
LUT_3D_SIZE 2
0 0 0
1 0 0
0 1 0
1 1 0
0 0 1
1 0 1
0 1 1
1 1 1
```

vtium blends the eight entries around each color. This warm table keeps red, lowers green by 5 per cent and blue by 15 per cent, so a mid gray of 0.5 becomes 0.5, 0.475 and 0.425:

```cube
# warm.cube: white becomes 1, 0.95, 0.85.
TITLE "warm"
LUT_3D_SIZE 2
0 0 0
1 0 0
0 0.95 0
1 0.95 0
0 0 0.85
1 0 0.85
0 0.95 0.85
1 0.95 0.85
```

A 1D table holds one curve for each channel, and data line i gives the outputs for an input of i / (N − 1). vtium blends between the two points around each channel's value. This table darkens the middle tones of every channel alike, much like a `gamma` of 0.8:

```cube
# darken.cube: each channel through the same curve.
TITLE "darken"
LUT_1D_SIZE 5
0 0 0
0.1768 0.1768 0.1768
0.4204 0.4204 0.4204
0.6986 0.6986 0.6986
1 1 1
```

vtium samples the file's table at the 33 steps of its own color table. A 3D table of 33 a side therefore passes into it unchanged, and a larger table is resampled to 33.

## Preset vtlooks

vtium comes with twelve vtlooks in `/usr/share/vtium/looks`. You can name one in a look section as it is, or copy one and change it:

| Preset | What it does |
|---|---|
| `amber` | Shows the screen in shades of amber, 255,176,0, with a contrast of 1.15, like an amber monochrome monitor. |
| `green` | Shows the screen in shades of green, 51,255,102, like a green phosphor monitor. |
| `white` | Shows the screen in shades of a slightly cool white, 230,235,255, like a paper-white monochrome monitor. |
| `protanopia` | Corrects the colors for a viewer with protanopia, who sees little red light. |
| `deuteranopia` | Corrects the colors for a viewer with deuteranopia, who sees little green light. |
| `tritanopia` | Corrects the colors for a viewer with tritanopia, who sees little blue light. |
| `crt` | Draws the screen as a CRT monitor: scanlines, curvature, glow and an aperture grille mask, each at its defaults. A head on the CPU path draws the scanlines and the mask, and leaves out the curvature and the glow. |
| `crt-afterglow` | Draws the screen as `crt` does, with the phosphor's afterglow after the scanlines. It is the one animated preset, so the GPU path redraws it at every refresh. See [Animated vtlooks](#animated-vtlooks). |
| `night` | Warms the screen like a night light: `levels` with a white of 255,180,110. |
| `high-contrast` | Pushes dark colors toward black and light colors toward white, with a contrast of 1.5. |
| `dim` | Darkens the screen with `levels` and a white of 160,160,160, then lifts the middle tones with a gamma of 1.2 so dark text stays readable. |
| `sharpen` | Sharpens edges by 0.5. It requires the GPU path, so a head on the CPU path draws the built-in vtlook instead. |

![btop on a 1920×1080 console under the crt-afterglow preset: the picture bows like a CRT's glass, scanlines cross the text, bright text glows, and changing numbers leave a faint afterglow](figures/looks-crt-afterglow-btop.png)

The picture shows btop on a laptop's 1920×1080 console under `crt-afterglow`, on the GPU path. The edges bow like a CRT's glass, scanlines cross the text, and bright text glows. Numbers that change leave a faint copy for a few frames. On this laptop's Intel GPU the preset draws at 98 frames a second.

Each phosphor preset leaves its `floor` at 0. To change a preset, copy it to `/etc/vtium/looks` under the same name and edit the copy. vtium then reads your copy instead of the preset. If your copy has an error, vtium reports it and the head draws the built-in vtlook, not the preset. Remove the copy and vtium reads the preset again.

## Animated vtlooks

Two of the shaders vtium ships change over time. `roll` reads the time and moves a faint bright bar down the screen. `afterglow` reads the frame it drew before, so a lit pixel fades out over a few frames. A vtlook that names either one is animated, and `crt-afterglow` is the one animated preset.

A shader file says in its header what it reads. The line `#pragma vtium time` gives the shader the time, and `#pragma vtium feedback` gives it its own previous frame. A vtlook can hold only one shader that reads its previous frame.

On the GPU path, vtium redraws each display that shows an animated vtlook at every refresh, even while nothing on the screen changes. Each redraw costs GPU time and power, and a laptop's panel cannot enter its self-refresh mode. Two keys of vtium.conf limit that:

- `look-clock` sets how often the display redraws. `refresh` redraws at the display's refresh rate, a number caps the frames a second, and `off` shows a still picture.
- `dpms-timeout` turns the displays off after a time with no input, and vtium stops redrawing them until they wake.

vtium also stops redrawing while you switch to another VT, and the animation starts again from the beginning when you return. The CPU path draws neither shader, so it never redraws on its own. See [Configuration keys](config.md) for both keys.

An afterglow keeps the frame before in two more textures the size of the display, about 16 MiB at 1920×1080. The fade counts frames, so under a `look-clock` cap it lasts longer.

This vtlook adds a slow rolling bar to an amber phosphor:

```vtlook
# /etc/vtium/looks/amber-roll.vtlook: an amber phosphor with a rolling bar.
version = 1

[spatial roll]
period = 12
strength = 0.1

[color tint]
color = 255,176,0
```

The time a shader reads goes back to 0 every hour. A period that divides an hour, such as 12 seconds, keeps the bar moving smoothly through that moment.

`vtium check-config` notes each animated vtlook when the heads draw on the GPU path:

```text
vtlook crt-afterglow is animated: the filter afterglow draws an afterglow from the previous frame, and vtium keeps that frame in two textures the size of each display. On the GPU path, a display that shows this vtlook redraws at each refresh. Each redraw costs power. look-clock limits or stops the redraws. dpms-timeout stops the redraws while the displays are blank.
```

vtium-config's Effects tab marks the animated vtlooks and shaders. Its picture of an animated vtlook shows the first frame, and the console shows the motion.

## Display requirements

The `[requires]` section says which displays the vtlook suits. Every key takes `any`, which sets no requirement. A key you leave out is `any` as well.

| Key | Values | Met when |
|---|---|---|
| `min-depth`, `max-depth` | `any`, `1`, `8`, `16` or `24`; `32` reads as `24` | the display's bits a pixel lie within the pair |
| `min-size`, `max-size` | `any` or `WxH` | the display mode's own pixels lie within the pair on each side |
| `min-dpi`, `max-dpi` | `any` or a whole number from 1 to 1000 | the display's density lies within the pair |
| `min-fps` | `any`, `refresh` or a whole number from 1 to 1000 | the filters keep this many frames a second; `refresh` is the display's refresh rate. See [The frame-rate floor](#the-frame-rate-floor) |
| `gpu` | `any`, `yes` or `no` | `yes` needs the GPU path, and `no` needs the CPU path |

A minimum above its maximum is an error. A display that does not meet the requirements draws the built-in vtlook, and the head's other displays keep the vtlook. vtium logs one line that names the display and the first requirement it misses:

```text
vtlook amber: display DP-1 (1280x800, 1 bit) draws the built-in vtlook because vtlook amber requires min-depth 24
```

vtium checks each display when the display joins the head and again at each modeset that may change its size, refresh or depth. vtium checks again each time the head moves between the GPU path and the CPU path, and after you rotate the head with Super+= or Super+-. A display can report one density across and another down, and a turn changes which one `min-dpi` and `max-dpi` read. A display that meets the requirements again draws the vtlook again.

## The frame-rate floor

A vtlook's spatial filters cost GPU time on every frame, and a slow GPU can fall behind a large display. So vtium measures each display on the GPU path before it keeps the vtlook. The display must reach its frame-rate floor: the higher of `look-min-fps` in vtium.conf and the vtlook's own `min-fps`. `look-min-fps` is `refresh` unless you set it, so a display must keep up with its own refresh rate. A vtlook's `min-fps` can raise the floor but never lower it, and only `look-min-fps = any` turns the measurement off.

To measure, vtium draws 8 frames of the vtlook off screen at the display's size and takes the median frame's time. It measures when the display joins the head and at each modeset. It measures again when the head moves to the GPU path, and when a reload changes the vtlook or `look-min-fps`. It never measures at every frame. A display that misses its floor draws the built-in vtlook, while the head's other displays keep the vtlook. vtium logs one line for it:

```text
vtlook film: display DP-1 (3840x2160, 24 bits) draws the built-in vtlook: measuring: measured 41 fps at 3840x2160, needs 60 (refresh)
```

The display stays on the built-in vtlook until its next modeset or the next reload. A head that draws without the GPU meets every floor. Before you install a vtlook, `vtium check-config` measures it on the machine's GPU at 1920×1080 and notes the rate against the floor of a 60 Hz display.

## The built-in vtlook

The built-in vtlook is named `default`. A head that names no vtlook draws it, and so does `vtlook = default`. The built-in vtlook changes no pixel, and no file can take its name. vtium never reads a file named `default.vtlook`, and `vtium check-config` reports one it finds in either folder as an error.

vtium carries the built-in vtlook's text as a template. To start a vtlook of your own, copy the template under another name and set its requirements:

```vtlook
# default.vtlook: a pure passthrough vtlook, which changes no pixel.
# vtium's built-in vtlook: a look that names no vtlook draws it. To make a
# vtlook of your own, copy this file under another name, uncomment the
# sections you want and set their values. Within a layer, filters run in the
# order of their sections.
version = 1

# Display requirements. A display that misses one draws the default vtlook;
# the head's other displays keep this vtlook. any is no constraint.
[requires]
min-depth = any     # any, 1, 8, 16 or 24 (32 reads as 24): bits a pixel
max-depth = any
min-size = any      # any, or WxH: the mode's own pixels
max-size = any
min-dpi = any       # any, or 1 to 1000: the density fonts are sized at
max-dpi = any
min-fps = any       # any, refresh or 1 to 1000: the frame rate to keep
gpu = any           # any; yes for the GPU path only; no for the CPU path only

# Spatial filters run on the GPU path only, before the turn. Each is the
# shader file of its name in /etc/vtium/shaders or /usr/share/vtium/shaders.
# crt has no shader file yet, so vtium reads its section and checks its
# values, and does nothing with it.

# [spatial scanlines]
# Darkens the last row of every period rows of the picture.
# period = 3        # integer, 2 to 8: rows from one line to the next
# strength = 0.3    # number, 0 to 1: how much each line darkens

# [spatial sharpen]
# Sharpens edges against the four nearest pixels.
# amount = 0.5      # number, 0 to 2: how strongly

# [spatial mask]
# Multiplies the picture by a CRT's phosphor pattern.
# kind = grille     # grille, grille-lite, slot or shadow: the pattern
# strength = 0.3    # number, 0 to 1: how much the pattern darkens
# size = 1          # integer, 1 to 4: the pattern's scale on the panel

# [spatial curvature]
# Bends the picture as a CRT's glass did.
# horizontal = 0.031 # number, 0 to 0.1: how far the left and right sides bow
# vertical = 0.042   # number, 0 to 0.1: how far the top and bottom bow
# vignette = 0.25    # number, 0 to 1: how much the corners darken

# [spatial glow]
# Spreads light from bright pixels onto their neighbors.
# strength = 0.3    # number, 0 to 1: how much light the glow adds
# radius = 4        # integer, 1 to 16: how far the light spreads, in pixels
# threshold = 0.5   # number, 0 to 1: how bright a pixel must be to glow

# [spatial crt]
# Draws the picture as a CRT: scanlines, a phosphor mask and a warp.
# pitch-x = 1       # integer, 1 to 8: pixels across one beam texel
# pitch-y = 3       # integer, 1 to 8: pixels down one beam texel

# Color filters run on both paths, merged into one table, after the turn.

# [color gamma]
# Raises each channel to the power 1 / gamma.
# gamma = 1.0       # number, 0.5 to 2: above 1 lightens the middle tones

# [color contrast]
# Scales each channel's distance from middle gray, then shifts it.
# contrast = 1.0    # number, 0 to 2: above 1 spreads the tones apart
# brightness = 0.0  # number, -0.5 to 0.5: added to each channel

# [color tint]
# Turns the screen toward one color, as a single-color phosphor.
# color = 255,176,0 # color, r,g,b: the phosphor's color
# amount = 1.0      # number, 0 to 1: how far toward it
# floor = 0.0       # number, 0 to 1: how far dark colors rise above black

# [color color-blind]
# Simulates a color vision deficiency, or corrects for it.
# kind = deuteranopia # protanopia, deuteranopia or tritanopia: the deficiency
# mode = correct      # simulate or correct: show it, or correct for it
# amount = 1.0        # number, 0 to 1: how much of the result to show

# [color cube]
# Maps each color through a table read from a .cube file.
# file =            # file, a .cube file, no path: the color table it reads

# [color levels]
# Maps black and white to colors of its own, each channel on a line.
# black = 0,0,0       # color, r,g,b: the color black becomes
# white = 255,255,255 # color, r,g,b: the color white becomes
```

## Errors

Any error in a vtlook makes the whole vtlook fail. The heads that take it draw the built-in vtlook instead. vtium logs one line for each such head, naming the first error and counting the rest:

```text
vtlook old (/etc/vtium/looks/old.vtlook:2): reading: expected version = 1 before [color sepia]; 1 more error; display group console draws the built-in vtlook instead
```

vtium reads the vtlook again when it next starts on the VT, and at a login after the list of active resources changed. `vtium check-config` lists the errors of every vtlook that vtium.conf names, one a line. Each line gives the file and line, the section, the stage and what vtium needs there. A vtlook can hold thousands of errors, so the check lists the first 64 and counts the rest. After a vtlook's errors, the check names each line of vtium.conf that chooses it. The examples below show a vtlook and the errors `vtium check-config` prints for it.

A missing version and a filter vtium does not have are two errors:

```vtlook-error
# /etc/vtium/looks/old.vtlook
[color sepia]
amount = 0.5
```

```text
/etc/vtium/looks/old.vtlook:2: reading: expected version = 1 before [color sepia]
/etc/vtium/looks/old.vtlook:2: color filter 1 of 1, sepia: checking: found sepia, expected gamma, contrast, tint, color-blind, cube or levels
```

A parameter's value outside its range:

```vtlook-error
# /etc/vtium/looks/soft.vtlook
version = 1

[color gamma]
gamma = 3
```

```text
/etc/vtium/looks/soft.vtlook:5: color filter 1 of 1, gamma: checking: invalid value 3 for gamma, expected a number from 0.5 to 2
```

A requirement with a value the key does not take:

```vtlook-error
# /etc/vtium/looks/panel.vtlook
version = 1

[requires]
min-depth = 12
gpu = maybe
```

```text
/etc/vtium/looks/panel.vtlook:5: requires: checking: invalid value 12 for min-depth, expected any, 1, 8, 16 or 24
/etc/vtium/looks/panel.vtlook:6: requires: checking: invalid value maybe for gpu, expected any, yes or no
```

A pair of requirements out of order:

```vtlook-error
# /etc/vtium/looks/big.vtlook
version = 1

[requires]
min-size = 1920x1080
max-size = 1280x800
```

```text
/etc/vtium/looks/big.vtlook:5: requires: checking: min-size = 1920x1080 exceeds max-size = 1280x800
```

vtium reads a `.cube` file when it builds the color table, and reports each fault in the file with the file's own line. The report names the vtlook's filter that reads the file. A table that does not match its size is one example:

```cube-error
# /etc/vtium/looks/panel.cube
TITLE "panel"
LUT_3D_SIZE 3
0 0 0
1 1 1
```

```text
5: found 2 data lines, expected 27, LUT_3D_SIZE 3 cubed
```

Under a vtlook `film` whose first color filter reads it, vtium logs that fault as:

```text
vtlook film (/etc/vtium/looks/panel.cube:5): color filter 1 of 2, cube: checking: found 2 data lines, expected 27, LUT_3D_SIZE 3 cubed; display group console draws the built-in vtlook instead
```

A keyword vtium does not read, a size out of range, two sizes in one file, and a line that is not three numbers are faults too:

```cube-error
# /etc/vtium/looks/odd.cube
LUT_3D_SIZE 2
LUT_1D_SIZE 4
LUT_3D_INPUT_RANGE 0 1
0 0 0
0.5,0.2,0.1
```

```text
3: found LUT_1D_SIZE after LUT_3D_SIZE, needs one of the two
4: found LUT_3D_INPUT_RANGE, expected TITLE, LUT_3D_SIZE, LUT_1D_SIZE, DOMAIN_MIN or DOMAIN_MAX
6: found "0.5,0.2,0.1", needs three numbers separated by blanks
6: found 2 data lines, expected 8, LUT_3D_SIZE 2 cubed
```

A `.cube` file that is not active, fails the ownership rule or is larger than 16 MiB counts as missing. vtium reports it at the reading stage, with the check the file failed.

A build of vtium without frame filters, such as the smallest build, reads no vtlook. For each head whose look names a vtlook, vtium logs one line and draws the built-in vtlook. `vtium check-config` reports the same for each vtlook that vtium.conf names.
