# Architecture

vtium is a Cargo workspace. Each crate owns one responsibility. The dependencies point one way only: from the binary down to the terminal state and the platform.

```text
vtium (binary)
├── vtium-broker-protocol   the messages between the broker and the drawer, and their socket (std and rustix only)
├── vtium-session-protocol   (feature `session-processes`): the messages between the compositor and a session process, and the socket and memory files that carry them (std and rustix only)
├── vtium-sandbox    (feature `session-processes`): the landlock domain each session process enters
├── vtium-platform   displays (KMS/DRM, fbdev), VT, seat, input, pty, event loop
├── vtium-settings   the key table, vtium.conf's line syntax and editor, and vtium.conf's sections: their reader, parser, rules, guards, complete-route check and one writer
│   ├── vtium-font   the cell's largest side, for font-size's bound (constants only)
│   ├── vtium-term   the scrollback's bounds and default (constants only)
│   └── vtium-render (feature `filters`): the frame filters' declarations (constants only)
├── vtium-devices    each device present described as the rules match it
│   ├── vtium-platform
│   └── vtium-settings
├── vtium-gpu        (feature `gpu`): vtium-render's `Gl` trait over vtium-platform's GL context, and a vtlook's spatial filters as each display's chain
│   ├── vtium-render     (feature `gpu`)
│   ├── vtium-platform   (feature `gpu`)
│   └── vtium-settings   (feature `filters`): the vtlook reader's types
├── vtium-render     frames to pixels: CPU compositor; GPU path behind a feature
│   ├── vtium-term   screen, cells, lines, scrollback, modes, SGR, replies
│   │   ├── vtium-parse   bytes to actions: the bounded escape-sequence parser
│   │   └── vtium-image   the image store, its rules, the handler trait, the decode types (feature `images`)
│   │       └── vtium-parse
│   ├── vtium-image  (feature `images`): the placements of the pictures it draws
│   └── vtium-font   glyphs: the built-in font, the glyph chunk format, sprites
└── vtium-image      (feature `images`): the image helper's requests and replies, the `auto` budget, animation

vtium-config (binary)   the configuration tool and the glyph helper: the drafts, the Flow view, and `serve`, which runs the font helper
├── vtium-font-helper   the font helper: the frits, every font decoder, the outline rasterizer and shaping, the pointer pictures
│   ├── vtium-font
│   ├── vtium-platform
│   ├── vtium-render     the pointer's bounds (constants only)
│   ├── vtium-sandbox    the kernel probes and the landlock domain the helpers share (rustix and landlock only)
│   ├── vtium-settings
│   └── vtium-term       the terminal's cluster width rule
├── vtium-config-widgets   the TUI's toolkit: its Backend, its rows of styled text, its colors, the shared list and the decoder of keys and replies
│   ├── vtium-font       the superscript and subscript a style carries
│   └── vtium-term       the terminal's cluster width rule
├── vtium-config-core   the configuration and the commands: the drafts, the store, the installs, the flow, the font scan and the specimens
│   ├── vtium-font-helper
│   ├── vtium-config-widgets
│   ├── vtium-devices
│   ├── vtium-font
│   ├── vtium-gpu        the console's GPU pipeline, which the Effects tab's picture of a vtlook's spatial filters draws through
│   ├── vtium-platform
│   ├── vtium-render     (feature `filters`) the frame filters' color tables for a look's specimen
│   ├── vtium-settings
│   └── vtium-term       the console's named palettes
├── vtium-devices
├── vtium-font
├── vtium-platform
├── vtium-settings
└── vtium-term       the terminal's cluster width rule and its palettes

vtium-image-helper (binary, `vtium-image`)   the sandboxed program that reads and decodes pictures (feature `images`)
├── vtium-image
└── vtium-sandbox

vtium-clipboard (binary, `vticlip`)   copies text to the console's clipboard from the command line
└── vtium-term       the clipboard's size bound

```

The tree shows the workspace as it is built today. vtium-term takes vtium-image as an optional dependency, behind vtium-term's `images` feature. vtium-image depends on vtium-parse alone. It names a line of the screen by an opaque key, so it never needs vtium-term (ADR-1100 D1, D10). vtium-render, vtium-platform and the binary also take vtium-image, each behind its own `images` feature. vtium-render reads from it the placements of the images a frame draws. The binary uses it to send the image helper its requests and to check the helper's replies. It also uses it to work out the `auto` budget for image storage, and to pick the frame each animated image shows. The minspec build, the default and smallest build, links none of the image code.

vtium-config, the configuration tool, is a binary of its own. A user runs it as `vtium config`. The console binary then replaces itself with vtium-config. That hand-off is the only part of the tool that the console binary holds (ADR-1201 D12). The install tree carries vtium-config beside the console. vtium-config is not part of the console's binary, and the minspec size budget does not count it, because that budget judges the console alone. The console also starts vtium-config as its glyph helper. The glyph helper reads the fonts of a frit (a font set file) and sends their glyphs to the console (ADR-1200). This keeps the font decoders and the rasterizer out of the console.

The console's tests take vtium-font-helper and vtium-config-core as dev-dependencies. They run the font helper in a process of their own, and check that the console and vtium-config agree on font files and on the problems that `vtium check-config` reports. vtium-config's TUI stays in vtium-config, so the console's tests build without it.

Two crates use `unsafe`:

- `vtium-platform`, for ioctls and FFI;
- `vtium-image-helper`, in its one module `src/fork.rs`, which forks the helper's worker (ADR-1101 D1).

The console binary's broker is the root process of the privilege split, which a build with the `split` feature compiles into the binary (ADR-1400 D4). It makes its calls that need `unsafe` through vtium-platform. vtium-platform's `src/drawer.rs` starts the drawing process. Its pre-exec hook runs in the forked child, moves descriptors with `dup2`, drops the capability bounding set with `prctl`, and reads back the ids with `getresuid` and `getresgid`. Its `src/account.rs` looks up the drawing process's account with `getpwnam_r` and `getgrouplist`, as it does for the image helper's. Its `src/fds.rs` calls `setsockopt` to turn off `SO_PASSRIGHTS` on the broker's end of its socket with the drawing process.

vtium-platform and vtium-image-helper carry `#![deny(unsafe_code)]`. Every other crate's library carries `#![forbid(unsafe_code)]`, the console's library `crates/vtium/src/lib.rs` among them. The console binary's `main.rs` carries `#![forbid(unsafe_code)]` too, so the broker, which is a module of that binary, cannot use `unsafe`. In both crates that use it, each site carries an `#[expect(unsafe_code, reason = "...")]` and a SAFETY comment. The `main.rs` files of `vtium-config`, `vtium-clipboard` and `vtium-image-helper` set no level, and they use no `unsafe`. A few integration tests under a crate's `tests/` use `unsafe` too, for example the counting allocators that measure memory.

`vtium-settings` holds two things that the console and vtium-config share:

- The key table. It lists every key and command-line option that vtium reads, with its type, default, bound and description. The console reads its configuration through the key table, and vtium-config shows and edits the configuration through it (ADR-1201 D1).
- The one reading of a vtium.conf line. The console's reader and vtium-config's line-by-line editor both use it.

From vtium-font and vtium-term, vtium-settings takes only constants: the bounds and defaults that the key table states. With the `filters` feature, vtium-settings also takes the frame filters' declarations from vtium-render, constants only, and reads each vtlook against them ([ADR-1304](architecture/render/ADR-1304-vtium-s-frame-filters-are-built-in-and-a-vtlook-file-chooses-them-and-sets-their-parameters.md) D10). vtium-settings also splits vtium.conf where its first section begins. It parses and evaluates the sections that [ADR-1401](architecture/platform/ADR-1401-heads-a-terminal-per-physical-display-placed-by-a-first-match-ruleset.md) and [ADR-1403](architecture/platform/ADR-1403-vtium-conf-holds-the-configuration-as-one-flow-from-the-displays-to-the-input-devices-and-vtium-config-draws-it.md) define:

- the heads, where a head is a terminal for one or more displays;
- the looks, where a look is what a head draws with, such as its frit and its size;
- the rules, which send each display and each input device to a head;
- the guards, which keep a person from locking themselves out of the console;
- the complete-route check, which looks for a display that is present and sent to a head, together with a keyboard that is present and reaches that head.

`vtium` links vtium-settings. `vtium check-config` runs the same parser and evaluator, so a file checked before it is installed gets the same verdict that it gets at boot. vtium-config links vtium-settings to edit a draft through the same line editor and section writer.

`vtium-devices` takes what vtium-platform reads about a display or an input device, and turns it into the identity that the rules match. Three parts of vtium decide through vtium-devices where a device goes: the console when it starts, `vtium check-config`, and vtium-config's Flow view. So all three place every device the same way (ADR-1403 D9).

`vtium-platform` makes its syscalls through rustix (vtium/vtium#6). There is one kind of exception: vtium calls libc where rustix has no call. These files do this:

- `src/fds.rs` calls `close_range` and `fcntl`, to mark descriptors close-on-exec, and with `split` calls `setsockopt` to turn off `SO_PASSRIGHTS`.
- `src/pty.rs` calls `close` in the pre-exec hook of the pty child.
- `src/vt/kernel.rs` takes a pending SIGUSR2 with `sigtimedwait`, so that the loop's signalfd does not report a VT release twice.
- `src/gpu.rs` ends the process with `_exit`, which runs no exit handler, while a render thread may still be inside the GPU driver.
- `src/rt_signal.rs` calls the signalfd, the signal set and mask, `pidfd_send_signal` and `pthread_kill`, because rustix has no safe call for real-time signals.
- `src/power.rs` calls the `kill` that signals PID 1.
- `src/image_helper/start.rs` calls `dup2` onto descriptor 3, reads the ids, calls `prctl` to drop capabilities, calls `close_range`, and sends a pidfd signal to the helper's process group.
- `src/account.rs` looks up the password and group databases, for the image helper's account and the drawing process's.
- `src/image_helper/identity.rs` reads the process's real, effective and saved group ids.
- `src/drawer.rs` calls `dup2` onto the drawing process's standard input and descriptor 3, calls `prctl` to empty its capability bounding set, and reads the ids back.
- `src/logind/localed.rs` and `src/image_helper/login.rs` call `free` on the strings that libsystemd's functions return.

Other files take only error numbers and types from libc.

With the `logind` feature, `src/logind.rs`, the files under `src/logind/` and `src/image_helper/login.rs` declare `extern "C"` blocks for the sd-bus and sd-login functions of libsystemd or libelogind. With the `libseat` feature, `src/seat/binding.rs` reaches libseat through the `libseat` crate, and declares the two C functions it needs to take libseat's log lines. With `gpu`, `src/gpu/gbm.rs` types the GBM functions it takes by name as `extern "C"` pointers.

The crate reaches three more C libraries at its boundary. DRM's ioctls go through `drm-ffi`. Keys go through libxkbcommon. The device monitor goes through libudev.

With the `gpu` feature, `src/gpu/` opens two more libraries when it makes a GL context or a GBM device. It links neither of them:

- libEGL, as `libEGL.so.1`, through khronos-egl's `dynamic` feature;
- libgbm, as `libgbm.so.1`, through libloading.

GL itself is reached through the function table that glow loads from EGL.

The crate's `unsafe` sites are these:

- the ioctls that rustix does not wrap, in `src/ioctl.rs`, with a test that each request number equals the kernel header's; and the console font's ioctls, in `src/vt/font.rs`;
- the mmap of a framebuffer, in `src/mmap.rs`;
- the close-on-exec marking, and `SO_PASSRIGHTS`, in `src/fds.rs`;
- the drawing process's start, in `src/drawer.rs`, and the account lookups, in `src/account.rs`;
- the real-time signals' set, mask, signalfd and `pidfd_send_signal`, in `src/rt_signal.rs`;
- power-off's kill, in `src/power.rs`;
- the pre-exec hooks of the pty child and of the suspend shell. These hooks make only raw syscalls. Both reset every signal's disposition and clear the signal mask. The pty child's hook also makes the child a session leader, with the pty as its controlling terminal;
- with `gpu`, the GL, EGL and GBM calls in `src/gpu/`:
  - opening libEGL and libgbm, and taking their functions by name;
  - GBM's device and buffers, and their queries;
  - EGL's displays, context, dma-buf images and device queries;
  - the GL functions that glow lacks, loaded by name;
  - every GL call of the safe GL type `Context`, which itself checks what keeps each call sound.

The list above leaves out the calls into libsystemd and libseat, the signal calls of `src/vt/kernel.rs`, and the image helper's start, identity and login. The crate's README lists every site. C stays at that boundary. The crate denies `unsafe_code`, so each site carries an `#[expect]` with its reason.

The console starts two kinds of child process: the session on the pty, and the suspend shell that the power keys start. It starts them from its main thread, which runs the event loop. Just before each start, that thread marks every descriptor that the child would inherit as close-on-exec (vtium/vtium#133). The console has other threads too: a render thread for each head, and three threads for each running font helper. A descriptor that another thread opens between the marking and the fork would slip past it. So a new thread that opens descriptors must revisit that call. When a session's child must wait for its systemd scope, the fork itself runs on a short-lived thread named `vtium-spawn`. The main thread starts that thread after the marking.

A console built with the cargo feature `split` runs as two processes. [ADR-1400](architecture/platform/ADR-1400-the-privilege-and-sandbox-model.md) D4 decides how vtium splits the console, and [its figure of the split](architecture/platform/figures/ADR-1400-split.svg) shows the design. A small broker keeps root and does only the jobs that need it. It holds the VT and DRM master, opens the input devices, and makes each pty and starts `login` on it. The drawer reads every byte the sessions print, keeps their terminals and draws them. It runs as the account `vtium` with no capabilities, and asks the broker over one socket for each device it needs.

Where no seat manager runs, the broker opens and hands out the devices itself. Under seatd, the drawer takes its seat from seatd and the broker refuses to open devices, while it still starts `login` and the helpers and runs the power keys. Under logind, on the split's seat unit `vtium-seat-split@.service`, the broker has a worker open a greeter session of the drawer's account, and the drawer takes its seat from that session. On `vtium-seat@.service`, whose PAM session systemd opens, vtium runs as one process, as root. A vtium started without root, the minspec build, and a machine without the account `vtium` also run as one process.

The packages build the feature `session-processes`, which builds `split` too and splits the drawer in two. The broker starts one session process for each console, as the account `vtium-session`, and passes it the console's pty master. The session process parses the console's output, keeps its terminal, and sends each frame to the drawer, now called the compositor, through a memory file and the messages of vtium-session-protocol. Each session process is not dumpable, and confines itself in a landlock domain of its own and a seccomp filter. The compositor reads no session's output, and checks every message a session process sends before it draws from it. A build with this feature splits only on a kernel whose landlock reports ABI 6 or later, as from Linux 6.12, and only when the account `vtium-session` exists. Otherwise it runs as one process and logs why.

A graphical program, such as a video player or a kiosk application, can take the display from a console without a VT switch. A program in the console sends setBackground, kmscon's private OSC string, and later setForeground to give the display back. This is the supported way to run a graphical program from one of vtium's consoles. vtium reads both strings behind the key `allow-display-ops` (ADR-1000, "Replies and policy"). On the kernel's VT, vtium puts to sleep every card that drives a display of the sending head. So vtium drops DRM master there, and the program opens the card and takes it. The shown console of each head that can no longer draw on any display gets a focus-out, and a focus-in when the hand-over ends. Under a seat manager, vtium ignores setBackground, and a graphical program runs in a session of its own on another VT. The binary's `src/app/hand_over.rs` holds these rules (ADR-1401 D16).

## The minspec build

The default build is minspec, the smallest complete console. It covers drm2d or fbdev, the CPU renderer, bitmap fonts, the parser and screen, the pty, and keyboard input. Images and the GPU path are features added on top. Every build, minspec among them, draws outline fonts through the font helper, vtium-config. `cargo build --profile minspec` builds it optimised for size. `make minspec` links the binary with packed relative relocations (DT_RELR). Such a binary needs glibc 2.36 at run time (vtium/vtium#143), and the link needs binutils 2.38. Tier 3 measures the binary's size and memory on every run. It fails a run whose binary is over the budget of 4,390,912 bytes. See [tools/tier3/README.md](https://github.com/vtium/vtium/blob/main/tools/tier3/README.md) for details.

minspec is judged against a single-board computer that presents a DRM buffer (vtium/vtium#75). Such a machine has:

- ARM cores, Cortex-A53 class or older, aarch64 and armv7;
- 512 MB of memory or less;
- a DRM dumb buffer to draw into, and no GPU that vtium uses;
- displays that may be small, down to SPI panels through tinydrm.

The smallest display vtium supports is a 320×240 panel with an 8×8 font, which gives a grid of 40 columns by 30 rows. On that display vtium starts, draws and stays correct. A shell, line editing and vim are usable there. vtium does not promise that a program that needs 80 columns fits. At 640×480 with an 8×16 font, the grid is 80 columns by 30 rows, and everything vtium supports is usable. The 8×8 font is the built-in Unscii-8. vtium draws in Unscii-8 whenever a character cell is less than 16 pixels high (ADR-1200 D7).

Tier 3's x86 variant keeps to the small-machine standard: a 1366×768 display, 1 vCPU, and 512 MB of memory.

`make arm` builds the minspec profile for `aarch64-unknown-linux-gnu` and `armv7-unknown-linux-gnueabihf`. `make arm-test` runs the workspace's tests on aarch64 under qemu-user. It needs neither a cross toolchain nor root. See [tools/arm/README.md](https://github.com/vtium/vtium/blob/main/tools/arm/README.md) for details.

## Other terminals

ADR-1000's tables have a column for each of several other terminals, among them xterm, foot, Ghostty, WezTerm, and kitty. For every mode and feature, a terminal's cell is filled where that terminal's behaviour was verified.

People and agents who work on vtium read the code of permissively licensed implementations, and they name the source of anything they adapt. For a GPL-licensed terminal, they read only its documentation and specifications. They may also run that program to compare its screens with vtium's. [CONTRIBUTING.md](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md) states the rule for kitty: "Implement from published protocol specifications and from permissively licensed implementations such as Ghostty, WezTerm, foot and libsixel. kitty is GPL-3.0, and its source is not read while working on vtium, by a person or by an agent. kitty as a running program may be used for black-box comparison." The rule keeps vtium's code under the MIT licence, so that anyone can use it.

## How it is judged

vtium's harness judges it in tiers. A baseline, in the list below, is a saved expected result that vtium's output is compared against.

- **Unit tests** in each crate, run by `cargo test`.
- **Conformance:** byte streams go in, and the screen state and replies that come out are compared with reviewed baselines. These tests cover the parser and the terminal state, with no display.
- **Capability probes:** each capability vtium claims has a probe that fails when the capability is missing. The probes are judged against the capability list (below).
- **Pixel tests (tier 2):** the renderer draws known screens, and the result is compared pixel for pixel with baselines.
- **VM runs (tier 3):** vtium's install tree boots on a VT of a QEMU/KVM guest that has a real KMS device. The harness types keys into it and compares its screenshots pixel for pixel with baselines. One variant is minspec on the small-machine standard. That variant also records the size and memory figures that [features.md](features.md#small-machines) lists. Its run with `make tier3-minimal` at `c107f9a` on 2026-11-01 gave 47 passes, 28 listed departures, and 16 cases against unapproved baselines, with no failure. Images have a variant of their own, `images-640x480`. It builds the install tree with the `images` feature, and it runs only when named, with `make tier3-images`. It judges the images against vtium's own baselines, which are unapproved. Tier 3 boots two pinned guests: Arch Linux from the archive snapshot of 2026-10-20, with systemd, and Debian 13 with sysvinit. See [tools/tier3/README.md](https://github.com/vtium/vtium/blob/main/tools/tier3/README.md) for details.
- **Fuzzing:** `make fuzz` runs each crate's fuzz targets for 60 seconds, or for the time that `FUZZ_TIME=N` sets. It appends a row for each target to that crate's `fuzz/runs.tsv`. It needs nightly Rust and cargo-fuzz. Fuzzing is not a gate.
- **VT review:** the maintainer judges a build by eye on a real VT, guided step by step. Only the steering session starts a review run. See [vt-review.md](vt-review.md) for details.

Work is built in bundles of items that do not collide. Each bundle is then evaluated once.

## Determinism

The screen, the scrollback, the modes, the cursor, the image store, and the replies follow from the bytes that a program sends. Time plays a part only at the places that the table below names.

| Rule | The check that fails when it breaks |
|---|---|
| **Chunking invariance.** The state after a byte stream does not depend on how the stream was split or how fast it came. Two things change when work is done, but never what state results: the input work bound (a fixed pixel count per input call), and the pause while an image decodes. | A property test feeds each stream whole, and again cut at random points: mid-UTF-8, mid-sequence, at the work bound, and across a pause. It compares the full state and the reply bytes. The streams come from a grammar-aware generator and from raw random bytes. A failure prints its seed. |
| **Bounds.** Every resource has a bound. The parser's bounds are in `vtium-parse`'s bounds table. The bounds of the image store, the scrollback and the replies are rows of their own crates' bounds tables, added with those crates. Input past a bound gives the state that its row describes. | A flood past each row of a bounds table gives that row's state. |
| **A lazy rewrap matches an eager one inside the scrollback's byte budget.** When the width changes, the oldest scrollback rows wait to be rewrapped. Inside `sb-memory`, they rewrap to the same result that rewrapping at once gives. Past it, which rows are dropped depends on what each row costs: as held, as waiting, or as rewrapped. So a lazy rewrap and an eager one may keep different oldest lines. The byte count is exact either way (ADR-1003's note of vtium/vtium#131). | `reflow_is_the_same_chunked_and_lazy_or_eager` and `the_byte_budget_holds_through_resizes_and_its_count_is_exact` (`crates/vtium-term/tests/reflow.rs`). |
| **Eviction follows the bytes.** The image store evicts images by rank first. Within a rank, it evicts by a per-store use clock that only stream events advance: a transmission, a placement, or a command that names an existing image, such as a kitty put or query by id (ADR-1100 D5). It evicts placed kitty images oldest transmission first. A reservation that cannot fit is refused before anything is evicted. A sixel placed on the screen's own lines is never evicted, so a store full of such sixels refuses. | The flood test, fed whole and fed chunked, ends in the same store, with frames drawn at different points. |
| **Time enters in named places only.** A decode that the helper does not finish in 2 seconds gets the `FAILED` reply. The timer is the binary's, `REPLY_TIMEOUT` in `crates/vtium/src/head/images.rs`. The helper is then stopped, and the next request starts a new one. Input stays paused until either outcome, so no input reorders around the decode. Mode 2026's timeout, held in the binary's `src/sync.rs`, changes when a frame shows, never the state behind it. The conformance runner's fixture host answers synchronously, so no case depends on time, and the chunking test runs against it. The binary's respawn limit is 5 quick restarts within 2 seconds. The binary gives it each exit's time from the monotonic clock, which the event loop reads. The limit decides only whether the session's command starts again, never the terminal's state. The binary's animation clock (`crates/vtium/src/animation.rs`, ADR-1102) gets the monotonic time at each turn of the event loop, and picks the frame that each animated image shows. It changes what a display draws, never the image store. The store records only the commands a program sent, so a replay prints the same store however long its stream took to arrive. The binary's frame clock (`crates/vtium/src/frame_clock.rs`, ADR-1305) also gets the monotonic time at each turn. It decides when a display on the GPU path draws a frame for a shader that reads the time or its previous frame, such as `roll` or `afterglow`. It also gives that frame its tick: the seconds and the frame count since the head's clock started. The tick reaches only the GPU's last pass and the history the afterglow reads, never the terminal's state, because vtium-term and vtium-image do not depend on vtium-render. A test, the frame-rate floor's run and tier 2's pictures give such a shader fixed ticks from time 0, never the clock's. | `clippy::disallowed_methods` denies `Instant::now`, `SystemTime::now` and `thread::sleep`. The list lives in the workspace `clippy.toml`. No crate allows the lint as a whole. Each function that reads the clock or sleeps allows it on its own, with an `#[expect]` that gives the reason. Outside tests, these functions are in seven crates. `vtium`, the console, reads the clock for its event loop, its timers and its animation clock. `vtium-platform` and `vtium-render` hold the timers. `vtium-config`, `vtium-config-core` and `vtium-config-tui` bound their waits for the console's replies, and date drafts and reports. `vtium-clipboard` gives up a write or a read of the terminal after a bound. `vtium-parse`, `vtium-term`, `vtium-image` and `vtium-font`, the crates that interpret a program's output, never read the clock outside their tests. The eviction test guards the render timer's effect on state. The respawn policy (`crates/vtium/src/respawn.rs`), the animation clock and the frame clock take the time as an argument, and their tests pass the times in. `two_time_schedules_give_the_same_text_scrollback_modes_and_replies` (`crates/vtium/src/app/clock_tests.rs`) feeds one stream to a head whose vtlook reads the time and its previous frame, on two schedules of times. The screen, the scrollback, the modes and the replies come out the same. The shader files' tests (`crates/vtium/src/gpu/shader_file_tests.rs`) draw `roll` and `afterglow` at given ticks. |
| **Smooth scrolling's pacing takes given times** (ADR-1310 D3). While the text slides, each frame moves the picture by a step that depends on the time since the display's previous frame. The catch-up time, the minimum speed and the maximum delay set the step. The slide, `crates/vtium/src/slide.rs`, reads no clock. Each frame takes the time of the loop's turn that draws it, the time the frame clock takes. The time decides only how far a display's picture lags the text, never the terminal's state. | The slide's tests, in `crates/vtium/src/slide/tests.rs`, pass the times in and count frames, never wall time. `one_new_line_slides_over_three_frames_also_after_a_pause` is one of them. `clippy::disallowed_methods` keeps `Instant::now` out of the slide, as out of the frame clock. |
| **Placement follows each device** (ADR-1401 D11). A display or an input goes to a head, to roaming, to ignore, or to off. Where it goes depends only on its own identity and the rules of vtium.conf. It never depends on the order in which devices are reported, or on when one is plugged in. The guards read the set of devices present, never their order. | `each_device_lands_the_same_in_every_report_order` (`crates/vtium-settings/tests/determinism.rs`) walks seeded, generated devices through generated rulesets, in every report order and at every hotplug point. It compares where each device lands. A failure prints its seed. |
| **No order from a hash.** std's `HashMap` iterates in a randomised order. So no code whose result reaches the screen, a reply, or eviction iterates over one. | `clippy::disallowed_types` denies `HashMap` and `HashSet`, listed in the workspace `clippy.toml`. No code allows the lint, and no code in the workspace uses either type. |
| **No input-reachable panic.** Arithmetic, casts and indexing on program-controlled values are checked, saturating or explicitly wrapping, and nothing unwraps. | `arithmetic_side_effects`, `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`, `indexing_slicing`, `unwrap_used`, `expect_used`, `panic`, `unreachable` and `todo` are denied in the `lib.rs` of `vtium-parse`, `vtium-term`, `vtium-image` and `vtium-render`. CI runs clippy with warnings denied. An allowed site carries `#[expect(..., reason = "...")]`. Tests and fuzzing build with overflow checks. |
| **No reflection.** A reply is built only from vtium's state, fixed strings, and values that vtium parses and re-encodes: numbers, a selector from a fixed set (such as the BEL or ST that ended the query), and hex. A reply never contains raw request bytes or text stored from the stream. So injected sequences can rewrite the screen, but they cannot type into the program that reads the replies. vtium prints an XTGETTCAP name in uppercase hex from the matched table entry. Title reporting answers with a fixed empty title, and OSC 52 reads stay off. | `no_reply_carries_the_requests_bytes`, a unit test in `crates/vtium-term/src/terminal/reply.rs`, sends every query vtium answers 200 times, with a random token in each field the query accepts. It fails if any reply holds 4 bytes in a row of the injected text, or a number written as the request wrote it, leading zeros included. `each_reply_is_pinned`, beside it, pins each reply's exact bytes for a fixed-state fixture. Each reply goes through `State::reply`, which names the `Query` it answers, and the `queries!` macro generates the test's list from that enum. So a reply that names a new `Query` joins the test's list. `the_title_report_is_empty`, in `crates/vtium-term/tests/replies.rs`, checks the title report after a hostile OSC 0 and OSC 2. `osc_52_query_gets_no_reply`, in `crates/vtium-term/tests/clipboard.rs`, checks that an OSC 52 query gets no reply. |

The release and minspec profiles set `panic = "abort"`, so any panic ends the console. They leave overflow checks off. A missed overflow then wraps around, which is defined behaviour. The lints and fuzzing are what find such an overflow.

## Tables, references and maps

A fact that vtium states in more than one place has one source. Where a test can be written, the other places are generated from the source or checked against it, and the test fails when they drift apart. The coverage map and the path tables are kept by hand, in the change that alters what they describe.

| Source | What is generated or checked | The test fails when |
|---|---|---|
| The mode table in `vtium-term`: one row per ANSI or DEC private mode vtium recognises, with kind, number, name, status (supported, partial, ignored, refused), default (fixed or a host setting), reset, what the host must do, terminfo, spec and tests | The dispatch's and the resets' calls into each mode's accessors, and the DECRQM replies; `docs/modes.md` and `docs/modes.tsv`, describing the build with `images` | The committed `docs/modes.md` or `.tsv` differs from the table; a number with no row (DEC 0-65535, ANSI 0-255) gets a DECRQM reply other than 0, or SM and RM of it change any of the terminal's state (cell contents, tab stops and image state included); a number with a row replies 0; SM, RM or DECRQM do anything but expand the table; a mode's state is reachable outside its accessors, which vtium enforces with module privacy; a supported mode's row names no test that sets and resets it, or names a test that does not exist |
| The parser's bounds: rows in `vtium-parse`'s `src/bounds.rs`, from which its constants take their values | The bounds table in the crate's README | The committed table differs from the rows |
| The capability list: each probe `works` or `missing`, with the issue for each gap; a `works` probe may name the feature it needs | The probe verdicts | A `works` probe fails, or fails to fail without its feature; a `missing` probe passes; a probe is not in the list, or the list names one that does not exist |
| The key table, `crates/vtium-settings/src/keys.rs`, which the binary reads its configuration by: one row per configuration key and command-line option, with its type, default, bound, the crate that reads it and its source | `docs/config.md` and the installed example, `crates/vtium/install/vtium.conf.example` | Either committed file differs from the table |
| The commented template of vtium.conf's sections, `crates/vtium-settings/templates/heads.conf` (ADR-1401, ADR-1403 D3). The compiled-in default frit has no template, because vtium-config writes no default frit as a file (ADR-1401 D6) | vtium's compiled-in configuration, parsed from it, and the sections of the example vtium.conf, `crates/vtium/install/vtium.conf.example`, which every build installs, cross-built images included | The compiled-in configuration differs from the template's parse (`the_compiled_in_configuration_is_the_parse_of_the_template`, `crates/vtium-settings/tests/template.rs`) |
| The terminfo entry | The XTGETTCAP table | The committed table differs from the entry |
| The conformance list of expected differences: each case where vtium's output differs from its baseline on purpose, with its reason, the specification vtium follows and vtium's expected output | The conformance runner's expected output | A case differs from its baseline and is not listed, or a listed case matches the baseline |

The coverage map lists each feature that vtium builds. For each feature, it lists the tests that guard it, the paths those tests reach (font, renderer, display), and the issue for each gap. A gap is either closed by a light test in the same change, or filed as an issue.

Every directory of tests or data carries a README with a table of what each path is.
