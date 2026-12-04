---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "browser for now, download only. Unknernel's readme has an example to a live environment. I believe we could launch our own from our github docs pages"
    via: the maintainer's answer in the steering session on 2026-11-22, about a page that launches the demo image, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "later, we can work out how to offer a downloadable item for qemu"
    via: the maintainer's answer in the steering session on 2026-11-22, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "When positioning the webasm experience we don't have to explain how it all works, just a reference to the tool mostly. We are using u kernel more as a tool than any part of vtium"
    via: the maintainer in the steering session on 2026-11-22, as the steering session's notes of that day record it
  - operator: aaronsb
    level: guided
    said: "a small directory of scripts in the demo to change some other common locales like our demo shows (allowing a user to interact in one of the languages, possibly an rtl language)"
    via: the maintainer in the steering session on 2026-11-22, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "The scripts just switch modes basically"
    via: the maintainer in the steering session on 2026-11-22, clarifying what the locale scripts do, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "These scripts may be useful for testing so we can include them as part of vtium but copy them into the rootfs with demo instructions"
    via: the maintainer in the steering session on 2026-11-22, on where the locale scripts live, as the steering session's notes of that day record it
  - operator: aaronsb
    level: guided
    said: "we could put a couple outline and bitmap fonts in there too, with some preconfigured frits/looks"
    via: the maintainer in the steering session on 2026-11-22, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "If we do this right, future releases just build the new rootfs and afford an updated experience on new features shipped"
    via: the maintainer in the steering session on 2026-11-22, as the steering session's notes of that day record it
  - operator: aaronsb
    level: directed
    said: "Build the demonstrator's whole first slice now: this record, the locale mode scripts, the builder with its fonts and font sets, the CPU image, the review inside the image and the release rebuild, and the browser page, on the emulator that looks best."
    via: the maintainer's answers that opened the wave after 0.1.0-alpha.11, 2026-11-22, as the steering session's notes of that day record them
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "Depending on how the browser emulator works, vtium's GPU path may be easier to bring up there than its CPU path."
    via: the maintainer in the steering session on 2026-11-22, as the steering session's comment on the GitHub issue for the demo image records it
    paraphrase: true
  - evidence: "A research prototype on 2026-11-22, kept on the branch research/demo-image at 44ccb7c36 (research/demo-image/report.md): one initramfs packed from `make install-tree`, Debian's static busybox as init and login, and the pinned bookworm libraries that tools/arm/sysroot fetches and checks. QEMU booted it with -kernel and -initrd. Measured: 11.7 MB compressed with zstd -19, 38 MB unpacked; 0.85 to 1.01 s from QEMU's start to vtium's drawn login prompt (4 runs, 1 vCPU); two vtium VTs, kitty graphics pictures through the image helper, vtium-config, and tools/vt/accept.sh running unchanged in the guest. A GPU flavour with bookworm's Mesa (44 packages) was 66.3 MB compressed and 242 MB unpacked, logged `text renderer [gpu]` under QEMU's virtio-vga-gl, and drew the gallery pixel for pixel as the CPU image did. With no udev daemon, vtium found its card and keyboards, but head-file rules that match a card, a connector or a path match nothing. vtium crashed when /usr/share/X11/xkb did not exist; 0.1.0-alpha.11 fixes it."
  - evidence: "The same report on tier 3's guest for comparison: its base image is 1.18 GB, and it reaches its console in about 16.5 s on 4 vCPU and 4 GB. It is headless and not built for interactive use."
  - evidence: "The same report's reading of unkernel at its v0.2.0 release (created 2026-11-12): a Linux kernel compiled to WebAssembly that runs unmodified aarch64 user programs on an emulated CPU. Its kernel configuration sets no CONFIG_VT. It offers a KMS device only in a browser with WebGL2, through virgl, and lists dumb buffers for 3D contexts as not done; elsewhere its display is fbdev. Its kernel and emulator are GPL-2.0-or-later, and its SDK and page are MIT."
  - evidence: "The survey of browser emulators on 2026-11-22, which booted the demo image's layout on each: v86 boots Debian bookworm's i386 kernel, whose bochs driver gives vtium real VTs, KMS with dumb buffers and a PS/2 keyboard, and Ctrl+Alt+F2 switched to a second vtium; vtium's first frame came 7.6 s after the page loaded, and generating Terminus at 8×16 took 50.5 s. unkernel ran the aarch64 build with no VTs (`vt: no VTs: using a fake VT`); vtium drew its CPU path on fbdev and on a virtio-gpu card's dumb buffers, and its GPU path through virgl on WebGL2 in headless Chromium; the font and image helpers did not start, because seccomp answered ENOSYS. unkernel's download is its kernel, 4.4 MB compressed, its page code, 0.12 MB, and the CPU initramfs, 11.9 MB; the GPU initramfs is 82 MB and ran in 1,536 MiB of guest memory. container2wasm showed only a serial console, and CheerpX's system calls made vtium panic at start."
  - evidence: "The measurement of v86 against unkernel on 2026-11-22, in headless Chromium 157, medians from the key event to the first changed animation frame, at 1024×768: a key at the prompt 28 ms on v86 and 23 ms on unkernel; Enter on the bottom line, which scrolls, 85 and 23 ms; `seq 1 2000` until drawn 397 and 222 ms; the gallery until drawn 1,114 and 362 ms; each Down arrow in `vtium-config tui` 130 to 280 and 88 to 131 ms; vtium's first frame 7.6 to 12 s on a cold boot and 0.3 to 0.5 s; Terminus ready 57 to 70 s and 1.4 to 2 s of page time, 399 ms after vtium asked on unkernel. At 800×600 on v86, Enter on the bottom line took 57 ms. No v86 setting but the display size changed the times, and turning v86's JIT off made every action 5 to 10 times slower. unkernel ran in headless Firefox 160 too. A prototype build that let the helpers run on a kernel without seccomp drew Terminus and both gallery pictures on unkernel."
  - evidence: "MDN's browser-compat-data 8.1.10 of 2026-11-19, read 2026-11-22: `WebAssembly.Suspending` (JSPI) without a flag from Chrome 137, Edge 137, Chrome for Android 137, Firefox 153, Firefox for Android 153, Safari 27 and Safari on iOS 27; caniuse gives 77% of global usage. unkernel's README: one CPU on the page's thread needs no cross-origin isolation; its kernel and emulator are GPL-2.0, and its SDK is MIT."
  - evidence: "The gap-check of ADR-1511 on 2026-11-30, which read unkernel's repository and its newest release, v0.3.0-261130-3ef745b; unkernel released 15 times between 2026-11-19 and 2026-11-30. Its kernel configuration sets CONFIG_SECCOMP and CONFIG_SECCOMP_FILTER since commit 0b65e72 of 2026-11-23 (\"Enable seccomp filters in the kernel (arm64 ABI, 12 KB), check them in kwtest\"), and sets no CONFIG_SECURITY_LANDLOCK and no CONFIG_VT. It unpacks gzip initramfs only: CONFIG_RD_ZSTD, CONFIG_RD_XZ, CONFIG_RD_LZ4 and the others are unset. The release's page.json names \"abi\": 4, the version of the interface between the page code and the kernel. unkernel-up.wasm, the one-CPU kernel that unkernel's own page loads, is 10.55 MB, and 3.91 MB gzipped; dist/web.mjs with dist/_chunks/core.mjs, the page code, is 1.75 MB, and 0.51 MB gzipped. JSPI and checkSupport() are unchanged."
  - evidence: "The same gap-check on hosting: GitHub Pages sends no COOP or COEP header (curl -sI https://vtium.github.io/vtium/), answers a Range request with 206, and lets a browser cache a file for 600 s. GitHub's documented Pages limits are 1 GB per published site, 10 minutes per deployment, and a soft limit of 100 GB of bandwidth a month; git's 100 MB limit per file applies to files pushed to a repository, not to a deploy from GitHub Actions. A GitHub release download redirects with no Access-Control-Allow-Origin header, so a page's fetch of it fails (measured with curl -H 'Origin: https://vtium.github.io' on an unkernel release file). Cloudflare Pages caps a file at 25 MiB (cloudflare-docs, pages/platform/limits.mdx)."
  - evidence: "The same gap-check measured the locale mode scripts' largest fonts from this machine's /usr/share/fonts: Noto Sans CJK Regular is 15.6 MB gzipped and Noto Color Emoji 9.9 MB. A first visit that carries them downloads about 42 MB, so GitHub Pages' soft limit allows about 2,400 first visits a month."
  - evidence: "The gap-check of a Debian root with apt for the browser demo, 2026-12-01, which read unkernel at v0.3.0-261130-3ef745b, vtium-demo at d578330 and vtium-debian at 98c4471. unkernel's Wisp proxy, wss://wisp.unkernel.dev:6680/, answered a WebSocket handshake from Origin https://example.github.io with 404 and from https://unkernel.dev with 101. unkernel's Debian mirror, mirror.unkernel.dev/deb, answered 403 'Origin not allowed' to a foreign origin on each uncached file. So unkernel's proxy and mirror admit only unkernel's origins. Ten public Debian mirrors answered with no Access-Control-Allow-Origin header. unkernel's own page reaches deb.debian.org through the SDK's fetch routes, not the proxy."
  - evidence: "The same gap-check on unkernel's disks: a distro is an EROFS or ext4 file system labelled kwroot, which the kernel's base initramfs mounts read-only under an overlay root, and the browser reads it by Range request, 256 KiB at a time. The overlay's upper layer lives on an ext4 data disk in the browser's private file system (OPFS), 4 GiB by default, held by one tab at a time. A new image does not rewrite the upper layer, so a file copied up earlier hides the new image's copy (unkernel's .agents/data-disk.md)."
  - evidence: "The same gap-check on the guest and the fonts: Debian 13's trixie-slim arm64 root has 78 packages, apt 3.0 and dpkg among them, and is 30.2 MB gzipped. The review's font sets name Arch paths. Seven trixie packages hold their fonts: 81.4 MB to download and 153 MB installed, under the SIL OFL 1.1, the Bitstream Vera license and Apache-2.0. Terminus's ter-v12n, ter-v16n and ter-v32n PSF files and Monoid Nerd Font Mono are in no Debian package. vtium-debian builds amd64 only and publishes no apt repository yet."
  - evidence: "The plan of the downloadable virtual machine, 2026-12-02, which read Debian 13's amd64 index on deb.debian.org and vtium-demo at 16f3e6d. Debian's generic kernel, linux-image-6.12.117+deb13-amd64, is a 108 MB package with a 12.2 MB vmlinuz. Its configuration sets CONFIG_VT, seccomp filters and landlock, and builds virtio_gpu, bochs, vmwgfx, vboxvideo, qxl and hyperv_drm as modules. The 50 modules for those displays, the disks, the network, the input, EROFS and overlay are 2.5 MB, compressed with xz. Debian's cloud kernel sets no CONFIG_DRM, no USB HID and no e1000. The Debian root is 267 MB unpacked: 105 MB with gzip -9, 79 MB with zstd -19 and 66 MB with xz -9. The GPU root is 455 MB unpacked and 128 MB with zstd -19. vtium-demo's Pages site was 364 MB of its 1 GB on 2026-12-02. GitHub's documentation of releases: each file must be under 2 GiB, and there is no limit on a release's total size or bandwidth. Tier 3's daily run boots its guests on a GitHub runner's KVM (tools/tier3/README.md)."
  - precedent: ADR-1500
  - precedent: ADR-1502
  - precedent: ADR-1505
  - precedent: ADR-1508
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "v86 works, but it feels pretty sluggish"
    via: the maintainer, after trying the v86 prototype page in the steering session on 2026-11-22, as the steering session's notes of that day record it; a study then measured v86 against unkernel
  - operator: aaronsb
    said: "I thin unkernel makes sense. it gives us a chance to add some configurables to vtium, basically disabling safety."
    via: the maintainer, after the study of v86 against unkernel, in the steering session on 2026-11-22, as the steering session's notes of that day record it; the rest of the answer, on the helpers' sandbox, is recorded in ADR-1200 and ADR-1101
  - operator: aaronsb
    said: "Message only"
    via: the maintainer, answering the fallback probe through the question tool in the steering session, 2026-11-22
    covers: [fallback]
  - operator: aaronsb
    said: "locale scripts that just switch modes"
    via: the maintainer, in the steering session on 2026-11-22, when the demonstrator was first planned
    covers: [what the scripts do]
  - operator: aaronsb
    said: "the scripts are intended to be more for test or verification, not something that ships with vtium. therefore, vtium shouldn't be built to accomodate them."
    via: the maintainer, in the steering session on 2026-11-22, on whether vtium switches the keyboard layout for the locale mode scripts, as the steering session's notes of that day record it
  - operator: aaronsb
    said: "I think I wanted to try and fit in the unkernel web experience before we build any other distro packages - so we can run it on github pages. I'm not against having an account on cloudflare to launch it there either"
    via: the maintainer on 2026-11-30, on fitting the browser demo in before any more distribution packages, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "it probably warrants it's own repo in the vtium org too"
    via: the maintainer on 2026-11-30, right after the answer on fitting the browser demo in, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "vtium-demo builds it (Recommended)"
    via: the maintainer's choice through the question tool on 2026-11-30, asked where the demo's build lives after the gap-check of this record against vtium's tree and unkernel's newest release, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "Carry the fonts now"
    via: the maintainer's choice through the question tool on 2026-11-30, between carrying the locale mode scripts' fonts in the first image and a smaller first image without them, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "apt from Debian"
    via: the maintainer's choice on 2026-12-01, between downloading the review's missing fonts from Debian with apt and font packs of vtium's own, as the steering session's brief for that day's gap-check records it
  - operator: aaronsb
    said: "this way we don't have to bake them into the image, and instead they become downloads after - and even better, they're just resources from our releases, or from a distro."
    via: the maintainer on 2026-12-01, on the fonts the review inside the demo needs, as the steering session's brief for that day's gap-check records it
  - operator: aaronsb
    said: "Take the lean of each of the gap-check's seven questions: a copy of Debian on the demo's own site, a Debian 13 root on unkernel's base, a fresh writable layer for each image, a root service that installs the fixed list, the fonts Debian lacks in the image, and the demo mapping the review's Arch font paths."
    via: the maintainer's answers to the questions of the gap-check of a Debian root with apt, 2026-12-01, as the project's decision notes of that day record them
    paraphrase: true
  - operator: aaronsb
    said: "it's much faster"
    via: the maintainer on 2026-12-01, after trying a build of the launch page that runs unkernel's kernel in a worker on several emulated CPUs, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "we could probably build a virtual machine image the user could just download, using an x86-64 kernel? Then we can say something in the demo page like if the virtual machine in the browser runs too slow, download and run this vmdk/qcow2 virtual machine (we can provide the image and the vm definition file in a compressed file?)"
    via: the maintainer on 2026-12-02, asking for a download for visitors whose browser runs the demo too slowly, as the project's decision notes of that day record it
  - operator: aaronsb
    said: "1. both 2. github releases - when we post a main release (alpha 14, for example) is when we build new images 3. bios for now - it's simpler and works for most people. 4. let's build it for cpu and gpu, because someone might alter the vm after they've downloaded it to work with their setup. also, we should at least offer advice to enable virgl to try out the gpu path. This is trust that vtium will properly use a cpu path if it's been built for gpu support (fallback) 5. every release"
    via: the maintainer's answers in conversation, 2026-12-02
    covers: [download formats, download host, download firmware, download GPU flavour, download cadence]
status: accepted
date: 2026-11-22
deciders:
  - aaronsb
related:
  - ADR-1303
  - ADR-1503
  - ADR-1509
  - ADR-1200
  - ADR-1101
---

# ADR-1511: A demo image built from each release's tree boots into vtium, and the vtium-demo repository's page boots it in a browser

## Summary

- **Decided:** vtium gets a demo image, a small Linux system that boots straight into vtium, so that a person can try vtium without installing it. A repository of its own, vtium-demo, builds the image from each release's install tree and publishes it with a launch page on its own GitHub Pages site, which vtium's site links. The image carries a few outline and bitmap fonts with ready-made font sets and looks, the Noto fonts that the locale mode scripts name, a color emoji font, the keyboard layouts and locale data its scripts need, and sample pictures. It also carries the locale mode scripts: each one switches the session into one locale and returns, and one of them is a right-to-left language. The scripts live in vtium's tree as a testing tool, and the builder copies them in. A login message (motd) says what to try and how to start the review that runs inside the image. Each vtium release tag starts a new image, which the page shows once it boots on the pinned emulator. The page boots the image in the browser on unkernel, a tool that runs Linux compiled to WebAssembly, and links unkernel as that tool. unkernel needs a browser with JSPI, and an older browser gets a message that names the browsers that work. The browser image draws with vtium's CPU path first. A download for QEMU and a GPU flavour come later.
  > Note 2026-11-24: the maintainer decided on 2026-11-22 that the locale mode scripts are tools for testing and verification, and that vtium is not built to suit them (`considered`). A script names the keyboard layout and does not switch it (D3). The image still carries the keyboard layouts of the scripts' locales, because the image's start script sets one of them in the demo's vtium.conf when the browser's language matches that locale, and vtium reads the layout at start.
  > Edited 2026-11-30: the maintainer gave the demo a repository of its own, vtium-demo, which builds the image, and chose to carry the locale mode scripts' fonts from the first version (`considered`, 2026-11-30). The bullet's second sentence read: "vtium's own tools in `tools/demo/` build the image from each release's install tree." Its third began: "The image carries a few outline and bitmap fonts with ready-made font sets and looks, the keyboard layouts". Its sentences on the release and the page read: "Each release rebuilds the image. A page on vtium's GitHub Pages site boots the image in the browser on unkernel, a tool that runs Linux compiled to WebAssembly, and links unkernel as that tool. unkernel needs a browser with JSPI, and whether the page falls back to v86 in an older browser is open." The maintainer answered the question of the fallback on 2026-11-22 (D6). The record's title read: "A demo image built from each release's tree boots into vtium, and a page on vtium's site boots it in a browser".
  > Note 2026-12-01: the maintainer chose to have the review's missing fonts downloaded after boot, from Debian with apt (`considered`, 2026-12-01). The image is now a Debian 13 root that unkernel reads in pieces, and it still carries the fonts this bullet names (D2). The fonts the review needs beyond those are Debian packages, which apt installs when the visitor accepts an offer (D7).
- **Trades away:** The image is not the system vtium runs on in daily use. It has no systemd, logind, PAM or seat manager, so tier 3 goes on judging those. A second repository builds and publishes the image, and the image's GPL programs need their sources offered beside it. The page and its boot check are JavaScript, because unkernel's SDK is, so they live in vtium-demo rather than in vtium's Rust tree. The fonts, layouts and locale data make the image larger than vtium needs in order to start, and a first visit downloads about 42 MB. In the browser, vtium runs inside an emulator that the project does not control, with no VTs, and its font and image helpers run without their landlock domain there.
  > Note 2026-11-24: the locale mode scripts switch no keyboard layout (D3). The layouts stay in the image for the start script that sets the browser's locale, as the note on the Decided bullet says.
  > Edited 2026-11-30: the demo moved to vtium-demo, the image carries the scripts' fonts, and unkernel's kernel gained seccomp filters on 2026-11-23 (D1, D2, D6). The bullet's third sentence read: "Each release gains a build step and a page to publish, and the image's GPL programs need their sources offered beside it." The sentence on JavaScript is new. The sentence on size ended at "in order to start", and the last sentence ended: "run without their seccomp filters and landlock domain there."
  > Note 2026-12-01: the 42 MB figure no longer holds. The live site's first visit was 58.3 MB on 2026-12-01. On a Debian root read in pieces, a first visit downloads only what the boot reads, which the gap-check estimates at 25 to 40 MB besides the kernel and page code (D7). The review's fonts are a second download of 81 MB, once per browser, when the visitor accepts the offer.
- **One-way?** No. The image is built output, and dropping it costs a build step and a page. Once people link to the launch page, its address is worth keeping.
- **Probes:**
  - *Confident (what the scripts do):* each locale mode script only switches the keyboard layout, the font set and `LANG`, and returns. It shows no lesson and no sample text. Is that the scope you want? (Answered 2026-11-22; see `considered`.)
  - *Not confident (fallback):* unkernel runs only in browsers with JSPI: Chrome and Edge from 137, Firefox from 153 and Safari from 27. In an older browser, the page could boot the same demo on v86 at 800×600 from a saved state, which is slower but runs everywhere. Should the page fall back to v86, rather than show a message that names the browsers that work? (Answered 2026-11-22; see `considered`.)
  - *Not confident (download formats):* D5's downloadable virtual machine can come as a QEMU bundle, a qcow2 disk with a start script. It can also come as an OVA, which VirtualBox and VMware import. Should a release carry both? The lean is both. One raw disk converts to either with `qemu-img`. QEMU alone asks a visitor on Windows or macOS to install QEMU and use a command line, while an OVA imports with a double click.
  - *Confident (download host):* vtium-demo's GitHub release carries the download as release files, rather than its Pages site. Is that right? The lean is yes. GitHub sets no limit on a release's size or bandwidth, and each file may be up to 2 GiB. The Pages site already holds 364 MB of its 1 GB, and its monthly bandwidth already serves the browser demo (`basis`).
  - *Not confident (download firmware):* the disk boots with BIOS only, rather than with BIOS and UEFI both. Is BIOS alone enough? The lean is yes. QEMU and VirtualBox start a new machine with BIOS, an OVF names its own firmware, and tier 3's guests boot that way. One boot path is one path to check, and UEFI can follow if a host needs it.
  - *Confident (download GPU flavour):* the first download carries the Debian root, where vtium draws with its CPU path, and no GPU flavour. Leave the GPU flavour for later? The lean is yes. On a real x86-64 core the CPU path is fast, and the GPU root adds about 48 MB compressed. Its virgl device needs QEMU with the host's OpenGL, which VirtualBox and VMware do not offer.
  - *Confident (download cadence):* vtium-demo's release watcher builds the download at each vtium release, beside the browser roots, and publishes it once it boots in QEMU. Every release, rather than by hand? The lean is every release. The builder already gives the same bytes twice, GitHub's runners offer KVM, as tier 3's daily run shows, and a step done by hand falls behind the releases.
  > Note 2026-12-02: the five probes above on the download are new, with D5's note of that day.
- **Inversion:** Between "a person installs vtium to try it", which means replacing the login prompt on a VT of their own machine, and "vtium ships a distribution of its own". The demo image is a minimal system built only to show vtium and to run its review, and each release rebuilds it.

## Context

vtium runs on a Linux virtual terminal (VT) in place of getty, the program that normally displays the login prompt. Trying it today means installing it on a machine and giving it a VT, which is a large step for someone who only wants to look. Earlier work planned a reusable image for reviewing vtium in a virtual machine, and that work now continues as this record.

A research prototype showed that a small image is cheap (`basis`). It packed vtium's install tree, a static busybox and a few pinned libraries into one initramfs of 11.7 MB, an archive the kernel unpacks into memory at boot. QEMU booted it to vtium's login prompt in about a second. vtium showed pictures and two VTs, and the acceptance pages of the VT review ran unchanged inside it. A second flavour with Mesa ran vtium's GPU path under QEMU's virgl device and drew the same pixels.

The maintainer asked for a page on vtium's site that boots the image in a browser, with a download for QEMU later (`basis`). The maintainer also asked for fonts with ready-made font sets and looks, for scripts that switch the session into another locale, and for each release to rebuild the image. The emulator that runs the image in a browser is a tool, not part of vtium. Later the maintainer gave the demo a repository of its own, vtium-demo, beside vtium-arch, the repository that packages vtium for Arch Linux (`considered`).

Several projects run a Linux kernel in a browser, and they differ in what vtium needs. A survey tried four of them (`basis`). v86 emulates a 32-bit x86 PC, boots an ordinary kernel and initramfs, and gives vtium real VTs and KMS. unkernel compiles Linux itself to WebAssembly and runs aarch64 programs, with a KMS device but no VTs. container2wasm showed only a serial console, and CheerpX's own system calls crashed vtium at start. The maintainer tried a prototype on v86 and found it sluggish, so a second study measured v86 against unkernel (`basis`). On unkernel's kernel as it was then, built without seccomp, vtium's font and image helpers refused to start, so vtium drew only its built-in font and showed no pictures until a prototype let the helpers run there. unkernel's kernel gained seccomp filters the next day, and a gap-check on 2026-11-30 read unkernel's newest release again (`basis`).

The review inside the image needs fonts that the image lacks, so the demo swaps three of its font sets and skips five of its pages. On 2026-12-01 the maintainer chose to have those fonts downloaded after boot, from Debian with apt, rather than packed into the image (`considered`). A gap-check then read how unkernel's own page runs Debian with apt (`basis`). unkernel's proxy and Debian mirror admit only unkernel's own origins, so the demo needs a source of its own.

> Edited 2026-12-01: the paragraph above is new.

Five words recur below. The **demo image** is the system that the builder makes. A **locale mode script** switches the session into one locale. **vtium-demo** is the repository that builds the image and publishes the launch page. The **launch page** is the page that boots the image. The **emulator** is the program that runs the image in the browser.

> Edited 2026-11-30: the Context gained the sentence on vtium-demo, the word vtium-demo, and the sentence on unkernel's seccomp filters (`considered`, `basis`). The fourth paragraph's last sentence read: "On unkernel's kernel, which is built without seccomp, vtium's font and image helpers refuse to start, so vtium drew only its built-in font and showed no pictures until a prototype let the helpers run there." The last paragraph began "Four words recur below", and its launch page was "the page on vtium's site that boots the image".

## Decision

### D1: what the demo image is, and how it is built

- **vtium-demo builds the image.** vtium-demo is a repository of its own in the vtium organization, beside vtium-arch, and it holds the launch page, the pinned unkernel files, the image builder, the boot check and a release watcher. At each vtium release tag, the watcher checks out vtium at the tag and builds an aarch64 install tree with `make install-tree`, and vtium's Makefile gains a switch that names the target triple for this. The builder packs the image, the boot check boots it on the pinned unkernel, and vtium-demo publishes the launch page on its own GitHub Pages site. The image is Debian 13's trixie-slim root, pinned, with busybox's init, vtium's install tree, the libraries vtium needs and the demo's own files.
  > Edited 2026-11-30: the maintainer chose that vtium-demo builds the demo (`considered`, 2026-11-30). The bullet's first sentence read: "**vtium's own tools build the image,** in `tools/demo/`, from the install tree that `make install-tree` stages for a release."
  > Edited 2026-12-01: the maintainer chose a Debian 13 root with apt (`considered`, 2026-12-01; D7). The bullet's last sentence read: "The image adds a static busybox, which serves as init, login and the basic commands, and a few libraries the binaries need."
- **vtium's tree keeps what a release must provide.** That is the install tree with its switch for the target triple, and the locale mode scripts (D3). vtium's release workflow and the publishing of vtium's site (ADR-1502 D5) do not change for the demo.
- **The page and its boot check are JavaScript,** because unkernel's SDK is. They live in vtium-demo, so vtium's own code, tests and tools stay in Rust.
  > Edited 2026-11-30: the two bullets above are new, with the maintainer's choice of vtium-demo.
- **Every input is pinned and checked.** The builder fetches the libraries and programs from a pinned Debian 13 (trixie) release and checks each one, as `tools/arm/sysroot` does for the ARM sysroot. The browser image runs on the kernel of the pinned unkernel release. The download for QEMU pins a kernel of its own, whose configuration has VTs and the display drivers the image needs. Two builds from the same tree and the same pins give the same image.
  > Edited 2026-11-30: the browser image runs on unkernel's own kernel (D6). The bullet's third sentence read: "The kernel is pinned too, and its configuration has VTs and the display drivers the image needs."
  > Edited 2026-12-01: the builder's pins move from Debian 12 (bookworm) to Debian 13, Mesa's for the GPU flavour included (`considered`, 2026-12-01). The bullet's second sentence named "a pinned Debian release".
- **The image is an EROFS disk labelled `kwroot`,** the form unkernel takes for a distribution's root. The base initramfs that unkernel's kernel carries mounts the disk read-only under an overlay root. The browser reads the disk in pieces, by range, as files are opened. busybox's init starts vtium in place of getty, and a demo user logs in with no password. In the browser, init starts one vtium (D6). The download for QEMU, whose kernel has VTs, starts vtium on two VTs.
  > Edited 2026-12-01: the maintainer chose a Debian root on unkernel's base (`considered`, 2026-12-01; D7). The bullet's first sentence read: "**The image is one initramfs compressed with gzip,** with no disk image, because unkernel's kernel unpacks only gzip."
  > Edited 2026-11-30: a gap-check found that unkernel's kernel unpacks only gzip, where the prototype used zstd (`basis`). The bullet read: "**The image is one compressed initramfs and a kernel,** with no disk image. busybox's init starts vtium on two VTs in place of getty, and a demo user logs in with no password."
- **The image runs vtium's path without systemd,** the one that tier 3's variants without systemd also test. It has no logind session, no PAM, no seat manager and no udev daemon. Tier 3 keeps judging everything those provide.

### D2: what the image carries

- **Fonts, font sets and looks.** A few outline and bitmap fonts whose licenses let vtium redistribute them, taken from the pinned fonts that vtium's tests already use. The image's vtium.conf defines ready-made font sets and looks, so a person can switch looks with vtium-config without installing anything. From its first version the image also carries the Noto fonts that the locale mode scripts name, Noto Sans CJK JP, Noto Sans Arabic, Noto Sans Hebrew and Noto Sans Devanagari, and Noto Color Emoji, so every script draws in its own font. A first visit then downloads about 42 MB, and a repeat visit comes from the browser's cache. The root itself is read in pieces (D1), so a font costs a download only when something opens it. The fonts that the review needs beyond these are Debian packages, which apt installs from the site's copy of Debian on the visitor's request (D7). Terminus's three PSF files and Monoid Nerd Font Mono, which no Debian package holds, stay in the image.
  > Edited 2026-11-30: the maintainer chose to carry these fonts in the first version rather than make a smaller first image (`considered`, 2026-11-30). The bullet's last three sentences are new.
  > Edited 2026-12-01: the maintainer chose a Debian root and apt for the review's fonts (`considered`, 2026-12-01). The bullet's last sentence read: "A second disk that unkernel reads lazily, in pieces as files are opened, is a later option if the download or the load time calls for it." The 42 MB of the sentence before it is the gap-check's figure of 2026-11-30, which the Trades away bullet's note updates.
- **Keyboard layouts and locale data.** The xkb layouts and the C library's locale data that the locale mode scripts need, and no more.
  > Note 2026-11-24: the scripts name the keyboard layout and do not switch it (D3, the maintainer's decision of 2026-11-22). The xkb layouts stay in the image for another reason: when the browser's language matches one of the scripts' locales, the image's start script writes that locale's layout into the demo's vtium.conf before vtium starts, and vtium reads the layout at start (the maintainer, 2026-11-22).
- **Sample pictures,** so that a person sees vtium show images. The prototype used two public-domain NASA photographs that tier 3's showcase already uses.
- **A login message.** The motd says what to try, lists the locale mode scripts, and says how to start the review inside the image.
- **The review inside the image.** The VT review's acceptance pages and the guides that can run there, started by one command in the image. Guides that need systemd or sudo stay out. The review offers to download the fonts its pages need (D7). Where it cannot, it walks the pages with today's substitutes and skips.
  > Edited 2026-12-01: the last two sentences are new (`considered`, 2026-12-01).
- **Each file's license.** The image lists the license of each program, font and data file it carries. vtium-demo offers the sources of the image's GPL programs beside each image it publishes, at their exact versions.
  > Edited 2026-11-30: vtium-demo publishes the image (D1). The sentence read: "Each release offers the sources of the image's GPL programs beside the image, at their exact versions."
  > Edited 2026-12-01: the Debian root adds 78 packages, and each gets a license row. The source of each GPL or LGPL one is linked at its exact version on snapshot.debian.org. Packages that apt installs at run time are not in the image. The site lists the licenses of the packages its copy of Debian serves, and each package installs its own copyright file (D7).

### D3: the locale mode scripts

- **Each script switches the session into one locale and returns.** It sets a font set that covers the locale's script and `LANG`, and names the keyboard layout that the locale uses. It shows no lesson, no sample text and no guided steps. The scripts are tools for testing and verification, so vtium gets no way to switch a console's keyboard layout for them.
  > Edited 2026-11-22: the maintainer decided that the scripts are test and verification tools and that vtium is not built to suit them (`considered`). So a script names the keyboard layout and does not switch it. The bullet's second sentence read: "It sets the keyboard layout, a font set that covers the locale's script, and `LANG`."
- **One of the locales is written right to left,** so a person can try vtium's right-to-left text.
- **The scripts live in vtium's tree** beside the VT review's tools, as a testing tool that tours and tests can use too. A test of their own runs under `make test-tools`.
- **The builder copies the scripts into the image,** and the motd and the image's instructions say how to use them.

### D4: each release rebuilds the image

- **vtium-demo's release watcher builds the image** at each vtium release tag, from the tree at that tag, and publishes it with the launch page once the boot check passes. So the demo shows the newest release that boots on the pinned unkernel. vtium's own release workflow does not build the image, and vtium's release does not wait for it.
  > Edited 2026-11-30: the maintainer chose that vtium-demo builds the demo (`considered`, 2026-11-30). The bullet read: "**The release workflow builds the image** from the release's tree and publishes it with the launch page, so the demo always shows the newest release. AGENTS.md's release step gains this once the builder exists."
- **A change that ships a feature adds what shows it.** A locale mode script lands in vtium's tree with the change. A look or a line of the motd lands in vtium-demo, before the release that ships the feature.
  > Edited 2026-11-30: the looks and the motd live in vtium-demo (D1). The bullet read: "**A change that ships a feature adds what shows it,** such as a look, a locale mode script or a line of the motd, in the same change."

### D5: the launch page

- **vtium-demo's own GitHub Pages site serves the launch page,** at `https://vtium.github.io/vtium-demo/`, and the page boots the image in the browser with the emulator. vtium's site, which ADR-1502 decides, links the launch page and publishes as before.
  > Edited 2026-11-30: the maintainer chose that vtium-demo builds and publishes the demo (`considered`, 2026-11-30). The bullet read: "**A page on vtium's GitHub Pages site boots the image in the browser** with the emulator. The site is the one ADR-1502 decides."
- **The page links and credits the emulator as the tool that runs the demo,** and does not explain how it works. The emulator is not part of vtium: no record treats it as a component of vtium, and vtium's code does not depend on it.
- **The emulator boots the image that D1 builds,** or the same tree built in the form the emulator needs, such as another architecture.
- **A download comes later.** A download of the image with a QEMU command, and a GPU flavour for QEMU, follow the launch page.
  > Note 2026-12-02: the maintainer asked for this download for visitors whose browser runs the demo too slowly (`considered`, 2026-12-02). The download is a virtual machine in one compressed file, with a disk image and a VM definition, and the launch page links it. Its disk holds an x86-64 build of D7's Debian root, with Debian 13's generic amd64 kernel and a boot loader of its own. The root is a writable ext4 file system there, so apt and the visitor's changes need no overlay and no data disk. Debian's generic kernel has VTs, the display drivers of QEMU, VirtualBox and VMware, seccomp filters and landlock (`basis`). So vtium starts on two VTs, as D1 says, and its helpers run fully sandboxed. apt in the virtual machine reaches Debian itself, at the root's pinned snapshot, and needs no copy of Debian. That is this note's agent's call. vtium-demo builds the download beside the browser roots, and a QEMU boot to the welcome checks it. Five probes in the Summary ask what stays open: the formats, the host, the firmware, a GPU flavour, and when it is built.
  > Note 2026-12-02, later: the maintainer answered the five probes (`considered`, 2026-12-02). The download comes in both forms, an OVA and a zip with a qcow2 disk and a QEMU script. It is a release file, built when a main release is posted and at every release after. Its disk boots with BIOS only for now. Its vtium is built with the GPU path and carries Mesa, in place of a CPU-only first download. vtium then draws with its CPU path in a VM with no GPU, and with its GPU path where the person gives the VM one. The download's notes advise turning on virgl to try the GPU path.

### D6: the page runs the demo on unkernel

The maintainer chose unkernel after a study measured it against v86 on the same image content (`considered`, `basis`). unkernel is faster at every action the study timed, and most where vtium redraws the whole screen. A typed key reaches the screen within one or two animation frames on both, so the difference shows when the screen scrolls, a TUI redraws or pictures arrive. The medians at 1024×768, with the helpers running on unkernel as the prototype let them:

| Action | v86 | unkernel |
|---|---|---|
| A key typed at the prompt, until it is drawn | 28 ms | 23 ms |
| Enter on the bottom line, which scrolls the screen | 85 ms | 23 ms |
| `seq 1 2000`, until the screen is drawn | 397 ms | 222 ms |
| The gallery's two pictures, until they are drawn | 1,114 ms | 362 ms |
| The Down arrow in `vtium-config tui` | 130 to 280 ms | 88 to 131 ms |
| vtium's first frame after the page loads | 7.6 to 12 s, on a cold boot | 0.3 to 0.5 s |
| The font's glyphs ready, after vtium asks for them | about 50 s | 0.4 s |

- **No saved state.** v86 needs a saved state of the guest, taken after its glyphs are made, to hide 50 s of glyph generation on each visit. unkernel boots the image itself, so the page loads the kernel and the initramfs and nothing else. On a first visit the browser downloads about 42 MB before vtium's login prompt: unkernel's one-CPU kernel is 3.9 MB compressed, its page code about 0.5 MB, and the CPU image with the fonts of D2 about 37 MB.
  > Edited 2026-11-30: the image carries the locale mode scripts' fonts (D2), and the gap-check measured unkernel's newest release, whose page code has grown (`basis`). The sentence read: "The browser downloads about 16.5 MB before vtium's login prompt: unkernel's kernel is 4.4 MB compressed, its page code 0.12 MB, and the CPU image 11.9 MB."
  > Note 2026-12-01: the image is now a Debian root read by range (D1). The page loads the kernel and the page code, and the boot reads only the parts of the root it opens. A data disk in the browser's own storage keeps the visitor's changes, one tab at a time (D7). The figures above are those of the initramfs.
- **The CPU path first.** vtium's CPU path draws on unkernel's display. In a browser with WebGL2, unkernel also offers a KMS device through virgl, and there vtium's GPU path runs with Mesa in the image. The GPU image is 82 MB, needs 1,536 MiB of guest memory, and its speed is untimed. So the first browser image is the CPU image that D1 builds, and a GPU page follows with the GPU flavour.
- **The release's aarch64 build.** unkernel runs aarch64 programs, so vtium-demo builds the release's tree for aarch64 with `make install-tree` (D1), and the browser image packs that tree, as D5 allows.
  > Edited 2026-11-30: vtium-demo builds the aarch64 tree (D1). The bullet's sentence read: "unkernel runs aarch64 programs, so the browser image packs the release's aarch64 binaries with the same tree, as D5 allows."
- **No VTs.** unkernel's kernel has no VTs, so vtium runs one console without a VT, and the page shows no switching between consoles. busybox's init starts one vtium there in place of D1's two. The download for QEMU keeps D1's kernel with VTs.
- **Browsers with JSPI.** unkernel needs JSPI, WebAssembly's interface for suspending a call into JavaScript. It ships turned on in Chrome and Edge from version 137, Firefox from 153 and Safari from 27, about 77% of browsers in use in November 2026. The page checks for it with unkernel's own support check before it boots anything. When the check fails, the page boots nothing and shows a message that names the browsers that work. The page carries no second emulator (the maintainer, 2026-11-22).

> Edited 2026-11-22: the maintainer answered the fallback probe against its lean. The bullet's last sentences read: "Whether a failed check falls back to v86 is the Summary's fallback probe. The lean is yes: v86 at 800×600, resumed from a saved state, where scrolling and redraws take about two thirds of their time at 1024×768 and the screen still holds 100×37 cells."
- **The helpers on unkernel's kernel.** unkernel's kernel has offered seccomp filters since 2026-11-23, and it has no landlock. So vtium's font and image helpers install their seccomp filters there, and the font helper's fallback filter stands in for its landlock domain, as ADR-1200 D15 and ADR-1101 D9 decide. The image's vtium.conf keeps the sandbox setting at its default. vtium-demo's boot check shows whether the filters install and work. If unkernel refuses them, the helpers fail as ADR-1200 D15 decides, and vtium draws only its built-in font and shows no pictures. The maintainer then chooses between `helper-sandbox=off` in the image's vtium.conf, which this bullet rules out, and a demo without the helpers. The guest runs inside the browser's own sandbox, and only the visitor, who already has a shell, can send it a font or a picture.
  > Edited 2026-11-30: a gap-check found that unkernel turned on seccomp filters on 2026-11-23, the day after this record (`basis`). The bullet's first three sentences read: "The kernel is built without seccomp and without landlock. vtium's font and image helpers then run without their filters and their landlock domain, and vtium logs the reason, as ADR-1200 D15 and ADR-1101 D9 decide. The image's vtium.conf keeps the sandbox setting at its default, so its log names the kernel as the reason." The sentences on the boot check and a refusal are new.
- **Static files, isolated by a service worker.** The page runs unkernel's kernel in a worker on several emulated CPUs, as unkernel's own page does. That needs cross-origin isolation, which a service worker on vtium-demo's GitHub Pages site provides, so the site still serves plain files. One CPU on the page's own thread stays the fallback.
  > Edited 2026-12-01: the maintainer chose the worker on several CPUs after trying it (`considered`, 2026-12-01). The bullet read: "**Static files.** With one emulated CPU on the page's own thread, unkernel needs no cross-origin isolation, so vtium-demo's GitHub Pages site serves the page as plain files."
- **Where the files are served.** The image and unkernel's kernel and page code go into the files that vtium-demo deploys to its Pages site, beside the page. A page cannot fetch them from a GitHub release, because release downloads send no CORS header. The GitHub Pages limits that apply are 1 GB per site, 10 minutes per deploy and a soft limit of 100 GB a month. git's limit of 100 MB per file applies to files pushed to a repository, not to a deploy from GitHub Actions. At about 42 MB a first visit, the soft limit allows about 2,400 first visits a month. The site also serves a copy of Debian's archive, limited to the review's packages (D7). Each visitor who accepts the review's fonts downloads 81 MB, so about 1,200 such visitors fit in the soft limit.
  > Edited 2026-12-01: the last two sentences are new (`considered`, 2026-12-01).
- **Cloudflare is a fallback only.** If the demo's bandwidth passes the soft limit, Cloudflare R2, with a CORS rule, serves the large files. If visitors should install any Debian package, a Cloudflare worker that passes all of Debian through is the later option (D7). Cloudflare Pages caps a file at 25 MiB, below the image's size.
  > Edited 2026-12-01: the sentence on the Cloudflare worker is new. A service worker now isolates the page on GitHub Pages (the bullet on static files). The bullet's third sentence read: "If several emulated CPUs are wanted, the page needs cross-origin isolation, whose COOP and COEP headers GitHub Pages cannot set, so the page moves to a host that sets them."
  > Edited 2026-11-30: the two bullets above are new, from the gap-check's study of hosting (`basis`). The bullet on static files named "GitHub Pages", which is now vtium-demo's site.
- **The kernel's source.** unkernel's kernel and emulator are GPL-2.0, and its SDK and page code are MIT. The launch page offers the source of the exact kernel it serves, beside the sources of the image's GPL programs (D2).
- **A young project, pinned.** unkernel was first published on 2026-11-12, ten days before this choice, and it releases about twice a day. On 2026-11-30 it was at v0.3.0-261130-3ef745b. The page pins one release of unkernel and takes the page code and the kernel from that release, because the release's `page.json` names `abi`, the version of the interface between them. vtium-demo moves the pin only once the image boots on the new release.
  > Edited 2026-11-30: the gap-check read unkernel's releases again (`basis`). The bullet's last sentences read: "and it releases daily. The page pins one release of unkernel, and a release of vtium moves the pin only once its image boots on the new one."

> Edited 2026-11-22: the maintainer chose unkernel after the study of v86 against unkernel (`considered`). D6 was headed "which emulator, an open question". It named the survey of unkernel, v86, container2wasm and WebVM, and set four criteria for the choice: the emulator boots vtium's CPU path or its GPU path, keyboard input reaches vtium as the kernel's input events, the size the browser downloads, and a license that lets vtium's site host or link the emulator. unkernel meets each of them. D6 also said that when the chosen emulator ran only vtium's GPU path, the browser image would be built with the GPU path, and the Summary asked whether that order was right. The study found that unkernel runs both paths, so the CPU image comes first and that probe is answered. The earlier text is in git at 837ff5cc2.

### D7: the image is a Debian root, and apt downloads the review's fonts on request

The review inside the image needs fonts that the image lacks. The maintainer chose to have them downloaded after boot, from Debian with apt, and took the gap-check's lean on each of its seven questions (`considered`, 2026-12-01).

- **Debian 13.** The image is Debian 13's trixie-slim root, pinned, which already carries apt and dpkg (D1). vtium-debian targets Debian 13, and unkernel's own Debian is trixie too. vtium's aarch64 build needs glibc 2.36, and trixie's glibc is newer.
- **The root disk.** The image is an EROFS disk labelled `kwroot`, and unkernel's base mounts it under an overlay root (D1). The page passes the disk as the distribution's root, with no initramfs of its own. The browser downloads only the parts of the root that the boot reads.
- **The network.** The page routes the guest's `deb.debian.org` to a copy of Debian on the demo's own Pages site, through the SDK's fetch routes. The copy holds Debian's signed index at a pinned snapshot date, and only the packages the review needs. apt checks Debian's own signature, so the demo keeps no signing key. The copy is on the page's own origin, so no CORS header is needed. The demo runs no proxy and no server, and needs no account.
- **Why a copy of its own.** unkernel's proxy and its Debian mirror admit only unkernel's own origins, measured on 2026-12-01 (`basis`). No public Debian mirror tried sends a CORS header either. Only the listed packages install, so `apt install` of any other package fails. A Cloudflare worker that passes all of Debian through stays the later option, if visitors should install anything.
- **The writable layer.** The overlay's upper layer lives on a data disk in the browser's own storage, so installed packages persist across visits. One tab holds the disk at a time, and a second tab boots without it and says so. Each image gets a fresh writable layer, so a new release starts clean and the offer asks again. A layer kept across images would hide the new image's files behind files copied up earlier, such as the demo's vtium.conf.
- **The offer.** The welcome at login gains one line that names the download and its size. `vtium-review` asks once, before its first page whose font set names a missing file. It names the fonts, the download and installed sizes, and where they come from, and says they stay in this browser. The list of packages is fixed and kept in the image.
- **A root service installs the list.** The demo user has no root and no sudo, and the image keeps its rule against setuid files. So init starts a small root service that installs the fixed list when the demo user asks, and does nothing else.
- **The fonts Debian lacks.** Terminus's three PSF files and Monoid Nerd Font Mono go into the image from pinned sources (D2). A signed apt repository of vtium's own waits for vtium-debian's.
- **The review's font paths.** The review's font sets name Arch Linux paths. The demo maps them to Debian's paths in the copies that `vtium-review` stages, so no vtium file changes for the demo. A vtium issue tracks naming the review's fonts by family, which finds them on any distribution.
- **Offline.** The page boots and runs with no network. Fonts installed on an earlier visit stay on the data disk and work offline. When the fonts are missing and the download fails, `vtium-review` says why in one line. It then walks the pages as today: three font sets swapped for the demo's own, and the pages whose fonts are missing skipped with the reason.
- **Slices, in order.** Each slice proves one thing:
  1. The review records the Debian package that owns a font, and finds a console font in Debian's folder. This slice is vtium's, and runs beside the others.
  2. The Debian root builds to the same bytes twice, and every file in it has a license row.
  3. The root boots on unkernel's base to the welcome, a file in the home folder survives a reload, and the bytes of a first visit are measured.
  4. apt installs a package from the site's copy of Debian, and a host the page does not route fails at once. It also shows whether the SDK's routes work in a worker with no proxy.
  5. After the visitor accepts the offer, the review finds every font its pages name, and the five skipped pages run.
  6. The sources page links each GPL or LGPL package of the root at its exact version. It follows slice 3, beside slice 4.
  7. The GPU flavour boots on the Debian root, with trixie's Mesa, and runs Boing.

> Edited 2026-12-01: D7 is new, with the maintainer's answers of that day.

## Consequences

### Positive

- A person can try vtium in a browser tab, without installing it or giving it a VT.
- Each release's demo shows that release's features, and a release whose tree no longer boots shows up when the image is built.
- The locale mode scripts serve the VT tours and tests as well as the demo.
- The image boots in about a second under QEMU, so the review inside it starts quickly. In the browser, vtium draws its first frame half a second after the page loads, with the font's glyphs ready about a second later.
- In the browser, the review's pages can run with the fonts they name, and the fonts a visitor installs stay for later visits (D7).
  > Edited 2026-12-01: the bullet above is new.

### Negative

- vtium-demo is a second repository to keep, with JavaScript in it, and its watcher follows each vtium release tag. vtium's release does not wait for the demo, so the boot check finds a release whose image fails to boot only after the tag.
  > Edited 2026-11-30: vtium-demo builds the demo (D1, D4). The bullet read: "Each release gains a build step and a page to publish, and the release waits for both."
- The image's GPL programs need their sources offered, and every font and data file needs its license listed.
- The image has no udev daemon, so head-file rules that match a card, a connector or a path match nothing, and plugging in a display shows nothing.
- The launch page depends on unkernel, which another project maintains, which is young, and which releases about twice a day, so the page pins a release and each move of the pin needs a boot of the new image.
  > Edited 2026-11-30: the bullet said that unkernel "releases daily".
- The browser demo has no VTs, so a visitor cannot try switching between consoles there.
- A browser without JSPI cannot run unkernel, so it gets a message that names the browsers that work.
  > Edited 2026-11-30: the bullet ended "so it gets the fallback or a message", which the maintainer's answer on the fallback of 2026-11-22 settles.
- A first visit downloads what the boot reads of the root, which the gap-check estimates at 25 to 40 MB besides the kernel and page code. The slice that boots the root measures it (D7). The review's fonts are a second download of 81 MB, once per browser.
  > Edited 2026-11-30: this bullet is new, with the maintainer's choice to carry the fonts.
  > Edited 2026-12-01: the image is a Debian root read by range (D7). The bullet read: "A first visit downloads about 42 MB, most of it the fonts of the locale mode scripts (D2)."
- Each release starts the visitor's writable layer afresh, so a visitor who accepted the review's fonts is asked again after each release. The browser's cache usually answers the repeated download (D7).
- Only the review's packages install from the site's copy of Debian, so a visitor cannot install anything else.
- The image carries Debian's 78 base packages, and each one needs a license row and, for GPL and LGPL ones, a source link.
  > Edited 2026-12-01: the three bullets above are new.
- A change that ships a feature also costs the content that shows it in the image.

### Neutral

- The image is not a tier of ADR-1505's verification ladder, and holds no golden. A check that the image boots belongs to the builder's work.
- The image's vtium.conf is a file in vtium's own format, so ADR-1510's rules apply to it as to any other vtium.conf.

## Alternatives Considered

- **Tier 3's guest as the demo.** Not taken: its base image is 1.18 GB, it takes about 16.5 s to reach its console, and it is headless.
- **An Alpine or Buildroot system.** Not taken: Alpine uses musl, and vtium's release binaries are built against glibc, so Alpine needs a second build of vtium. Buildroot is a whole build system to keep.
- **A download for QEMU first.** Not taken: the maintainer chose the browser first and the download later.
- **The demo in vtium's tree, built by vtium's release workflow and served from vtium's site.** Not taken: the maintainer gave the demo a repository of its own (`considered`). There the page and its boot check can be JavaScript, as unkernel's SDK is, while vtium's tree stays Rust, and vtium's release and the publishing of its site stay as they are.
- **A smaller first image that leaves out the scripts' fonts,** so that their scripts draw from unifont's glyphs, which the font sets fall back to. Not taken: the maintainer chose to carry the fonts from the first version (`considered`). A second disk that unkernel reads lazily stays a later option.

> Edited 2026-11-30: the two alternatives above are new.

- **vtium's terminal and renderer compiled to WebAssembly, with no Linux beneath them.** Not taken for this record: an emulator boots the same image that a release builds, with vtium's own platform code. A WebAssembly port would be a second build of vtium to keep. This is this record's agent's call.
- **Locale mode scripts that live only in the image.** Not taken: the maintainer placed them in vtium's tree so that tests and tours can use them.
- **v86 as the emulator.** Not taken: it boots the image with real VTs and runs in every browser with WebAssembly, but the actions that redraw the whole screen take 1.8 to 3.7 times as long there as on unkernel, and the maintainer found it sluggish. Its GPU path cannot run, since v86 has no GL device. The maintainer chose a message over v86 as the fallback for browsers without JSPI.
  > Edited 2026-11-30: the bullet's last sentence read: "It may stay as the fallback for browsers without JSPI, which the fallback probe asks."
- **container2wasm or CheerpX.** Not taken: container2wasm's emulators show only a serial console in the page, and CheerpX implements Linux's system calls itself, which crashed vtium at start. CheerpX's own license also limits who may host it.
- **Font packs of vtium's own for the review.** Not taken: the maintainer chose apt from Debian, so the fonts are downloads after boot (`considered`, 2026-12-01).
- **unkernel's own Debian image.** Not taken: its init starts a shell, not vtium, and it carries unkernel's own tools. The demo builds a root of its own in the same form (D7).
- **unkernel's proxy or its Debian mirror.** Not taken: both admit only unkernel's own origins (`basis`).
- **A proxy of the demo's own,** which reaches any site. Not taken: it needs a host with TLS, an account, a monthly cost and rules that keep it from being an open relay.
- **The initramfs kept, with apt added.** Not taken: the demo would rebuild by hand the overlay and the data disk that unkernel's base provides, and would hold installed fonts in memory.
- **sudo for the demo user.** Not taken: the image keeps its rule against setuid files, and a root service grants the one action the offer needs (D7).
- **One writable layer kept across releases.** Not taken: a file copied up earlier would hide the new image's copy, so the demo would show a release with stale files.

> Edited 2026-12-01: the seven alternatives above are new.
