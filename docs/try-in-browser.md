# Try VTium in your browser

Run a Linux console in a browser tab, or [download the demo VM](#try-the-downloadable-vm) to save changes and try a second virtual terminal. Neither option changes the login screen on your computer.

<div markdown>
<p>
<button type="button" id="vtium-demo-load" class="md-button md-button--primary" style="line-height:inherit">Load the demo on this page</button>
<a class="md-button" href="https://vtium.github.io/vtium-demo/">Open the demo in its own window</a>
</p>
<div id="vtium-demo-frame"></div>
</div>

<script>
// The demo loads only on a click, never with the page. The docs site and the
// demo are both served from https://vtium.github.io, so the frame has the
// page's own origin and needs no cross-origin headers. unkernel runs the demo
// on one CPU on the frame's own thread, so it needs no cross-origin isolation.
document.getElementById("vtium-demo-load").addEventListener("click", function () {
  var frame = document.createElement("iframe");
  frame.src = "https://vtium.github.io/vtium-demo/";
  frame.title = "The vtium demo";
  frame.style.cssText = "display:block;width:100%;height:min(85vh,44rem);border:1px solid var(--md-default-fg-color--lightest)";
  document.getElementById("vtium-demo-frame").appendChild(frame);
  this.disabled = true;
}, { once: true });
</script>

Choose **Load the demo on this page**, then **Start the demo**. The first visit downloads about 52 MB for the CPU version or 94 MB for the GPU version.

## What you see

Click the screen, type `demo` at the login prompt, and press Enter. Leave the password blank. The welcome screen lists programs to try, including an image gallery and a language switcher.

Try a larger font without saving a permanent change. A **look** combines a font set, size, color scheme, and effects.

1. Run `vtium-config tui`. The editor opens on **Flow**.
2. Press Alt+L for **Looks**. Highlight `cullet-large` and press `u`.
3. Press `k` during the countdown to keep the look for this session. Any other key, or waiting for the countdown to end, restores the previous look.

To compare individual fonts, press Alt+N for **Fonts**. Press Enter on the first row to switch between family and writing system. Select a family to see its preview.

The browser guest has no sudo. You can try a look without installing it. For a complete save and login test, use the downloadable VM.

## Try the downloadable VM

The [demo releases](https://github.com/vtium/vtium-demo/releases) include an x86-64 Debian VM. Choose the release with the same tag as the version of vtium you want to try.

| If you use | Download | Start the VM |
|---|---|---|
| VirtualBox or VMware | `vtium-demo-vm-x86_64.ova` | Import the appliance and start it. |
| QEMU on Linux or macOS | `vtium-demo-vm-x86_64-qemu.zip` | Unzip the archive and run `./run-qemu.sh start` in the extracted folder. |
| QEMU on Windows | The same zip file | Open a command prompt in the extracted folder and run `run-qemu.bat start`. |

Log in as `demo` with no password. This account can run sudo without a password inside the VM. The virtual disk keeps your changes across reboots.

The VM runs vtium on VT 1 and VT 2. Try a look as above, keep it with `k`, then press Ctrl+S to review the changes. Press Ctrl+S again to save and follow the prompts on the console. Log out and back in to check the result. See [Change the configuration](change-the-configuration.md) for more examples.

## What runs underneath

The browser demo uses [unkernel](https://github.com/pithings/unkernel) to emulate a 64-bit ARM computer in WebAssembly. The [demo builder](https://github.com/vtium/vtium-demo#readme) builds the browser images and the downloadable VM from the same vtium release tag.

The browser guest has a single console. Ctrl+Alt and a function key cannot switch between VTs there. The GPU version uses Mesa and virgl to send rendering commands to WebGL2 in your browser. You can also run the CPU version.

## Why it feels slower than a terminal in your browser

The guest does the work of both the application and the terminal. A keystroke travels through the emulated Linux input device to the shell. When the shell replies, vtium lays out the text and renders a frame before the browser can show it.

Animation makes the cost easy to see. For every frame of the Boing Ball demo, the program creates an image, compresses it, and sends it through the terminal. vtium decodes and renders the image inside the same emulated machine.

## The browsers that run it

unkernel uses JavaScript Promise Integration (JSPI) to pause WebAssembly while it waits for the browser. The launch page checks for this feature and lists compatible browsers if yours lacks it.

## How the demo differs from vtium on your machine

BusyBox starts vtium and handles login in the demo. Features that depend on systemd, logind, or PAM, including [the systemd watchdog](systemd.md#a-hung-vtium-and-the-watchdog), need a different setup.

In the browser guest, the kernel lacks Landlock. The font and image helpers use an additional seccomp filter to restrict access before they open files. See [Helpers in a sandbox](home/security-and-system.md#helpers-in-a-sandbox).

To run vtium on your own console, start with [Try vtium on one VT](tutorial-try-vtium.md).
