# Use a shader written for Ghostty

You can use a [Ghostty](https://ghostty.org) shader to add bloom or a CRT effect to the Linux console. Start with a `.glsl` file that defines `mainImage` and reads the screen through `iChannel0`, as in [Shadertoy](https://www.shadertoy.com). vtium translates the shader when it loads the file. If you just want a CRT effect, try the [built-in presets](looks.md) first.

## What you need

Run `vtium --version` and check for both `filters` and `gpu`. Verify that [your display uses the GPU](home/where-it-runs.md#the-gpu-path). A display group using CPU rendering cannot run a Ghostty shader.

These shaders use desktop OpenGL. Your driver must support OpenGL 4.2 or later, or OpenGL 3.3 with `GL_ARB_shading_language_420pack`. It must also support sharing textures through EGL. vtium creates a second OpenGL context for these shaders.

If your GPU supports only OpenGL ES, vtium skips the effect and logs the reason. See [OpenGL ES support](https://github.com/vtium/vtium/issues/498).

## Install the shader

Keep the `.glsl` extension. As root, install the file with mode 0644. Then activate the shader as your regular user. Check `vtium config diff` first because `--install` saves your whole draft.

```
# install -D -m 644 -t /etc/vtium/shaders crt.glsl
$ vtium config activate /etc/vtium/shaders/crt.glsl --install
```

The file must be [active and trusted](concepts/resources.md). Root must own the shader and each directory in its path. Nobody else can have write access.

## Name it in a vtlook

Create the effects file `/etc/vtium/looks/tube.vtlook` as root. Use the shader's filename without `.glsl` as the section name.

```vtlook
# /etc/vtium/looks/tube.vtlook: Ghostty's CRT shader.
version = 1

[spatial crt]
```

Set `vtlook = tube` in `/etc/vtium/vtium.conf` at the top level or in the relevant `[look NAME]` section. Run `vtium check-config` and [reload the configuration](configure.md#the-file). The empty section is intentional. Ghostty shaders take no parameters. You can add other [filters](looks.md) before or after this step.

If another shader loads, check the search order. vtium searches `/etc/vtium/shaders` before `/usr/share/vtium/shaders`. In each directory it prefers `NAME.vtshader` to `NAME.glsl`.

A shader that reads the time, through `iTime`, `iTimeDelta` or `iFrame`, makes the vtlook animated. The display then redraws at every refresh, as [Animated vtlooks](looks.md#animated-vtlooks) describes, and `look-clock` and `dpms-timeout` limit the redraws. vtium decides this from what the compiled shader reads, so a shader that never reads the time costs no redraws. The time starts at 0 when vtium starts drawing on the VT, and again each time you switch back to it.

A Ghostty shader can cost more GPU time than vtium's own filters. vtium measures each display against its [frame-rate floor](looks.md#the-frame-rate-floor), as it does for every vtlook. A display that falls behind draws the built-in vtlook and logs why.

## Check that it loaded

For VT 2 in direct mode, run `journalctl -b -u vtium@tty2.service`. Substitute your own VT and unit. Look for the shader filename and the display connector. A successful load looks like this.

```text
vtlook tube (/etc/vtium/looks/tube.vtlook:4): spatial filter 1 of 1, crt (/etc/vtium/shaders/crt.glsl), on head console, display HDMI-A-1: loaded in Ghostty's dialect on the desktop OpenGL context 4.6 (Core Profile) Mesa 25.3.1. The translation report is empty.
```

An empty translation report means vtium provides every input the shader reads. If the report lists missing inputs, set `debug` in `vtium.conf` and restart vtium to see the details.

```text
vtlook tube (/etc/vtium/looks/tube.vtlook:4): spatial filter 1 of 1, trail (/etc/vtium/shaders/trail.glsl), on head console, display HDMI-A-1: loaded in Ghostty's dialect on the desktop OpenGL context 4.6 (Core Profile) Mesa 25.3.1. The translation report has 2 lines: 2 uniforms set to 0. vtium's debug log lists the lines.
```

The shader can still run with substitute values.

| The line | What it means |
|---|---|
| `uniform iCurrentCursor: the uniform reads as 0, because vtium does not set the uniform` | The shader reads a value that Ghostty provides and vtium does not yet. The shader sees 0 there, so the effect that depends on it may not show. |
| `uniform glowAmount: the uniform reads as 0. The shader declares the uniform itself, and vtium does not set the uniform.` | The shader declares a uniform of its own, which nothing sets in Ghostty either. |
| `sampler iChannel1: each read of the sampler returns black, because vtium gives only iChannel0` | The shader reads a second texture, which Ghostty does not provide either. |

vtium takes the report from what the compiled shader actually reads, never from a search of the text. A name inside code that the shader leaves out, such as an `#if` branch that is off, makes no line.

A load failure disables effects on the affected display. Other displays in the group keep their effects. Check the warning for the cause.

- **The driver refused the file.** The warning gives the compiler's messages, with the line numbers of your `.glsl` file, and ends by saying that a shader in Ghostty's dialect must define `mainImage(out vec4 fragColor, in vec2 fragCoord)`. A shader written for another program, such as a libretro shader, fails this way.
- **The GPU cannot run it.** The GPU offers no desktop OpenGL, or one older than 4.2 without `GL_ARB_shading_language_420pack`. The warning gives the GPU's reason.
- **The display is too large.** A Ghostty shader can read any pixel of the frame, so vtium must draw the whole frame in one piece. A display wider or taller than the GPU's largest texture needs several pieces, so it draws the built-in vtlook. The warning names the shader.

## What vtium does not support yet

Shader coordinates start at the bottom left. vtium supplies the display size, frame count, and time. Some other inputs have fixed values.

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
