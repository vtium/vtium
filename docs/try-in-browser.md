# Try vtium in your browser

You can try vtium without installing anything. The demo boots a small Linux system straight into vtium, inside your browser tab. You log in, and vtium renders your session the way it does on a real console: color emoji, images, and text in scripts from Arabic to Japanese.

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

The button loads the demo's own page here, and that page's Start button boots the system. A first visit downloads about 52 MB.

## What you see

The page shows vtium's screen at 1024×768. Click the screen to type, and log in as `demo`, with no password. The login message lists what to try, such as the picture gallery and the looks in `vtium-config tui`. It also names scripts that switch your session to another language, including one written right to left. [vtium-demo's README](https://github.com/vtium/vtium-demo#readme) describes everything the system holds.

## What runs underneath

The demo runs on [unkernel](https://github.com/pithings/unkernel), a tool that runs Linux compiled to WebAssembly in a browser. unkernel runs programs built for 64-bit ARM, so the demo carries vtium's aarch64 build. Each vtium release gets a new demo, which the repository [vtium/vtium-demo](https://github.com/vtium/vtium-demo) builds from that release's files.

Inside the tab, the system starts one vtium on the display that unkernel gives the page. vtium renders on the CPU there. unkernel's kernel has no VTs, so Ctrl+Alt and a function key switch to nothing.

## The browsers that run it

unkernel needs JSPI, a feature that lets WebAssembly wait for the browser. Chrome and Edge 137 and later have it, and so do Firefox 153 and later, and Safari 27 and later. In any other browser, the demo's page boots nothing and names these browsers instead.

## How the demo differs from vtium on your machine

The demo is a small system built to show vtium. On a real machine, vtium takes the place of the login prompt on your VTs and works with systemd and logind. The demo's system has no systemd, logind or PAM, and busybox starts vtium and handles the login. So the parts of vtium that work with them, such as [the watchdog](systemd.md#a-hung-vtium-and-the-watchdog) and the fallback to a login prompt, have nothing to work with there.

vtium's font and image helpers still lock themselves in before they read a file. unkernel's kernel has no Landlock, so a further seccomp filter takes the place of the helpers' Landlock domain, as on any kernel without Landlock. See [Helpers in a sandbox](home/security-and-system.md#helpers-in-a-sandbox) for details.

To run vtium on your own console, start with [Try vtium on one VT](tutorial-try-vtium.md).
