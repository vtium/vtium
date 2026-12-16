# Use a shader written for Ghostty

[Ghostty](https://ghostty.org), a terminal emulator, can run custom shaders over its window with its `custom-shader` setting. People share many of them, such as CRT screens, bloom and cursor trails. Each one is a `.glsl` file in the style of [Shadertoy](https://www.shadertoy.com): it defines a function `mainImage` and reads the screen through `iChannel0`. vtium runs such a file as its author wrote it, on the console's GPU path. You install the file, name it in a vtlook, and vtium translates it each time it loads it. This page walks through those steps, what the log tells you, and what vtium does not support yet.

## What you need

vtium draws a Ghostty shader on the GPU path, so the head must draw with the GPU. vtium must be built with the `filters` and `gpu` features, and `vtium --version` names them on its `features` line. Turn on `hwaccel` in vtium.conf, as [Configuration keys](config.md) describes. A head on the CPU path leaves the shader out, as it leaves out `sharpen`, `curvature` and `glow`.

Ghostty compiles a shader as desktop GLSL, the shading language of desktop OpenGL, and many shaders rely on its rules. So vtium compiles it the same way, in a second, desktop OpenGL context beside the one it draws everything else in. The GPU's driver must offer desktop OpenGL 4.2 or later, or OpenGL 3.3 with the extension `GL_ARB_shading_language_420pack`. Mesa's drivers and NVIDIA's driver offer it on most desktop and laptop GPUs. The driver must also let the two contexts share textures through EGL. vtium makes the second context only while a vtlook holds a Ghostty shader.

Some GPUs offer only OpenGL ES, among them many in single-board computers. On such a GPU, vtium draws the display with the built-in vtlook, which changes no pixel, and logs a warning that says why. See [the issue for GPUs with OpenGL ES alone](https://github.com/vtium/vtium/issues/498).

## Install the shader

Copy the file into `/etc/vtium/shaders` as root, then activate it. `install` gives the copy root as its owner and mode 0644:

```
# install -D -m 644 -t /etc/vtium/shaders crt.glsl
$ vtium config activate /etc/vtium/shaders/crt.glsl --install
```

vtium uses a shader file only while it is active, which means that `/etc/vtium/batch.conf` lists its full path. The file must also pass the rule that vtium applies to every file it uses as a resource. Root owns the file and each folder above it, and neither the group nor other users can write any of them. [Active resources](concepts/resources.md) explains both checks.

Leave the file as it is. vtium needs no header in it and changes none of its text. The `.glsl` suffix tells vtium that the file is written for Ghostty.

## Name it in a vtlook

A vtlook names the shader by its file's name without `.glsl`, in a `[spatial NAME]` section:

```vtlook
# /etc/vtium/looks/tube.vtlook: Ghostty's CRT shader.
version = 1

[spatial crt]
```

Then name the vtlook in vtium.conf, as `vtlook = tube`, or in a look. [Vtlook files](looks.md) covers where a vtlook lives and how a look names it. A Ghostty shader takes no parameters, so its section holds no lines. A vtlook can put color filters and other spatial filters before or after it. vtium runs the Ghostty shader as a step of its own, over the whole frame, as Ghostty runs it.

In each shader folder, vtium looks for `NAME.vtshader` first and `NAME.glsl` second, and it looks in `/etc/vtium/shaders` before `/usr/share/vtium/shaders`. So keep the name of your `.glsl` file apart from the shaders vtium ships. vtium also declares a filter named `crt` that has no file yet, and a `crt.glsl` you install takes its place.

A shader that reads the time, through `iTime`, `iTimeDelta` or `iFrame`, makes the vtlook animated. The display then redraws at every refresh, as [Animated vtlooks](looks.md#animated-vtlooks) describes, and `look-clock` and `dpms-timeout` limit the redraws. vtium decides this from what the compiled shader reads, so a shader that never reads the time costs no redraws. The time starts at 0 when vtium starts drawing on the VT, and again each time you switch back to it.

A Ghostty shader can cost more GPU time than vtium's own filters. vtium measures each display against its [frame-rate floor](looks.md#the-frame-rate-floor), as it does for every vtlook. A display that falls behind draws the built-in vtlook and logs why.

## Check that it loaded

vtium logs one line for each Ghostty shader on each display, each time it sets the display up. For a shader that loaded, the line names the vtlook, the shader's file, the head and the display, and ends like this:

```text
vtlook tube (/etc/vtium/looks/tube.vtlook:4): spatial filter 1 of 1, crt (/etc/vtium/shaders/crt.glsl), on head console, display HDMI-A-1: loaded in Ghostty's dialect on the desktop OpenGL context 4.6 (Core Profile) Mesa 25.3.1. The translation report is empty.
```

Read the log with `journalctl -b -u vtium@tty2.service`, for the VT you use. The version in the line is the one the GPU's driver gives, with the driver's name.

The translation report lists what the shader uses that vtium does not provide. An empty report means the shader gets everything it reads. Otherwise the line counts the report's lines, and vtium logs the lines themselves at the debug level. Set `debug` in vtium.conf and restart vtium to see them:

```text
vtlook tube (/etc/vtium/looks/tube.vtlook:4): spatial filter 1 of 1, trail (/etc/vtium/shaders/trail.glsl), on head console, display HDMI-A-1: loaded in Ghostty's dialect on the desktop OpenGL context 4.6 (Core Profile) Mesa 25.3.1. The translation report has 2 lines: 2 uniforms set to 0. vtium's debug log lists the lines.
```

Each line of the report names one thing, and the shader keeps running with it:

| The line | What it means |
|---|---|
| `uniform iCurrentCursor: the uniform reads as 0, because vtium does not set the uniform` | The shader reads a value that Ghostty provides and vtium does not yet. The shader sees 0 there, so the effect that depends on it may not show. |
| `uniform glowAmount: the uniform reads as 0. The shader declares the uniform itself, and vtium does not set the uniform.` | The shader declares a uniform of its own, which nothing sets in Ghostty either. |
| `sampler iChannel1: each read of the sampler returns black, because vtium gives only iChannel0` | The shader reads a second texture, which Ghostty does not provide either. |

vtium takes the report from what the compiled shader actually reads, never from a search of the text. A name inside code that the shader leaves out, such as an `#if` branch that is off, makes no line.

A shader that does not load leaves the display on the built-in vtlook, and the head's other displays keep their vtlook. vtium logs a warning in place of the line above, which says why:

- **The driver refused the file.** The warning gives the compiler's messages, with the line numbers of your `.glsl` file, and ends by saying that a shader in Ghostty's dialect must define `mainImage(out vec4 fragColor, in vec2 fragCoord)`. A shader written for another program, such as a libretro shader, fails this way.
- **The GPU cannot run it.** The GPU offers no desktop OpenGL, or one older than 4.2 without `GL_ARB_shading_language_420pack`. The warning gives the GPU's reason.
- **The display is too large.** A Ghostty shader can read any pixel of the frame, so vtium must draw the whole frame in one piece. A display wider or taller than the GPU's largest texture needs several pieces, so it draws the built-in vtlook. The warning names the shader.

## What vtium does not support yet

vtium gives a Ghostty shader the names Ghostty gives it. Ghostty counts a pixel's place from the bottom left of the screen, and vtium hands the shader its places and the screen the same way. The time, the frame count and the screen's size come from vtium's own clock and display. These names read 0, or a fixed value, for now:

| Names | What the shader reads | Why |
|---|---|---|
| `iCurrentCursor`, `iPreviousCursor`, `iCurrentCursorColor`, `iPreviousCursorColor`, `iCurrentCursorStyle`, `iPreviousCursorStyle`, `iCursorVisible`, `iTimeCursorChange` | 0 | vtium does not give shaders the cursor yet, so cursor trails and cursor glows draw nothing. See [the issue for the cursor's values](https://github.com/vtium/vtium/issues/498). Each one the shader reads is a line of its report. |
| `iPalette`, `iBackgroundColor`, `iForegroundColor`, `iCursorColor`, `iCursorText`, `iSelectionForegroundColor`, `iSelectionBackgroundColor` | 0 | vtium does not give shaders the terminal's colors yet. Each one the shader reads is a line of its report. |
| `iMouse`, `iDate`, `iFrameRate`, `iChannelTime`, `iChannelResolution`, `iSampleRate` | 0 | Ghostty leaves them at 0 too, so they make no line. |
| `iFocus`, `iTimeFocus` | 1 and 0 | A console draws only while its VT is shown, so the shader always has the focus. |

Three other things wait for later work, which [the issue for the rest of Ghostty's dialect](https://github.com/vtium/vtium/issues/498) tracks:

- A GPU that offers OpenGL ES alone draws the built-in vtlook in place of the shader.
- A command that checks a shader and prints its translation report before you install it, `vtium-config shader-check`, does not exist yet. Until then, the debug log holds the report.
- A shader cannot be tuned yet. A `NAME.vtshader` file beside `NAME.glsl` takes its place, but vtium reads it in vtium's own dialect, not Ghostty's. `vtium-config shader-import`, which will draft such a file from a Ghostty shader, comes with that work.

The translation report also lists each warning the GPU's compiler gave for the shader, one line for each. vtium writes the report only when its debug log is on, and to get the warnings it compiles the shader once more, so a shader cache cannot hide them.

## Report a shader that does not work

When a shader does not draw as it does in Ghostty, open an issue on [vtium's tracker](https://github.com/vtium/vtium/issues) and attach:

- the shader's file, or a link to where you found it;
- vtium's log line for the shader, and its translation report from the debug log;
- the warning, if vtium logged one in place of the line;
- the GPU and its driver, as the log line's OpenGL version names them;
- vtium's version, from `vtium --version`.

The report says what the shader uses that vtium leaves at 0. Adding support for those names removes their lines, so the report is often enough to tell what is missing.

## The compile cache

The GPU's driver compiles each shader, and most drivers keep the result in a cache on disk, so the next start skips the compile. A vtium that runs as a root process and a drawing process keeps the cache in `/var/cache/vtium/gpu`. Under systemd, vtium's unit sets `CacheDirectory=vtium`, so systemd makes `/var/cache/vtium`. Without systemd, vtium makes the folder itself. [The GPU driver's shader cache](systemd.md#the-gpu-drivers-shader-cache) gives the details. A vtium that runs as one process leaves the cache where the driver puts it by default.

To clear the cache, remove the folder as root. vtium makes it again, empty, at its next start:

```
# rm -r /var/cache/vtium/gpu
```

Without a cache, the driver compiles each shader at each start. On a GPU this takes a few milliseconds. On Mesa's llvmpipe, which draws on the CPU, it took a median of 91 ms for each of 37 Ghostty shaders measured, and 1.25 s for the slowest.
