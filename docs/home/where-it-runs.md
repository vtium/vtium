# Hardware requirements

vtium runs on Linux PCs, laptops, and ARM boards. It supports x86_64, aarch64, and armv7. Every build can render on the CPU. You need a working Linux display driver, but you can run without GPU acceleration.

![vtium on a 320×240 display: a ruler of 40 columns, a colored directory listing, the 16 background colors, six color names, bold, faint, underlined, reversed and struck words, a box of sprite lines around cpu, mem and load figures, a line of Latin-1, four underline styles, a progress bar at 50%, and a prompt](../showcase/small/small-console.png)

## Small machines

The [smallest build](../features.md#small-machines), minspec, targets a board with 512 MB of memory and a 320×240 screen. The [small-screen examples](../showcase/small-machines.md) show how much text fits. Choose the full build if you need images, right-to-left text, GPU effects, or logind integration.

## The GPU path

vtium uses [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager) to display the terminal. On systems without DRM, it can use the older Linux framebuffer interface, fbdev.

Hardware acceleration requires OpenGL ES 3.0 and a driver that works with [Mesa](https://www.mesa3d.org/)'s EGL and GBM libraries. The test suite runs on AMD hardware, on a virtual GPU through virgl, and on Mesa's software renderer, llvmpipe. It does not cover NVIDIA's proprietary driver.

The `vtium` and `vtium-git` packages enable acceleration by default. If initialization fails for a display group, vtium logs the reason and renders that group on the CPU. Monochrome displays with one bit per pixel always use the CPU. To disable acceleration, add `no-hwaccel` to `vtium.conf`.

To check which renderer each display uses on VT 2, run the following command as root.

```sh
journalctl -b -u vtium@tty2.service --grep 'text renderer'
```

Look for `text renderer [gpu]` or `text renderer [cpu]` next to the display name.

## How vtium starts

vtium starts in place of getty, the program that normally prompts you to log in. In direct mode it opens display and input devices itself or uses seatd when available in a libseat build. In seat mode it gets access through logind.

See [Permissions and security](security-and-system.md#with-systemd-and-logind-and-without-them) for startup options, session recovery, and what happens if vtium fails.
