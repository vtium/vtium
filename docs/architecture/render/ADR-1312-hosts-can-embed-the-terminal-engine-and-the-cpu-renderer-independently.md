---
contract: adr/v1
kind: decision
verb: add
capability: renderer
basis:
  - operator: aaronsb
    level: directed
    said: "The engine and renderer are separate components. Each has a Rust API first and a C ABI for other languages. A host can use either component alone. The renderer carries the character coverage of the display class."
    via: the steering session's account of the maintainer's library decision on 2026-12-09
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "one last thing which may be something we perform first - a ghostty-like library seperation of concerns. look up ghosttylib 1.0 release to see what I mean"
    via: the maintainer discussing the next alpha on 2026-12-20
  - evidence: "An external Rust host built against a5bee396b on 2026-12-20 reproduced the autowrap rows and cursor, drained a queue of replies, and rendered the same cells from two sources. The measurements and limits are under Context."
  - upstream: "Mitchell Hashimoto, Libghostty 1.0, 2026-11-06, https://mitchellh.com/writing/libghostty-1-0"
  - precedent: ADR-1001
  - precedent: ADR-1300
  - precedent: ADR-1400
  - precedent: ADR-1510
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related:
  - ADR-1001
  - ADR-1200
  - ADR-1300
  - ADR-1400
  - ADR-1510
---

# ADR-1312: Hosts can embed the terminal engine and the CPU renderer independently

## Summary

- **Decided** — An editor can feed bytes to libvtium and read the screen and replies. A second host can supply its own rows to the CPU renderer and get pixels. The same frame interface connects both libraries in the console. This proposal covers the first public interfaces.
- **Trades away** — A small initial interface leaves some console features private. A host that keeps a picture while the terminal accepts more input must copy the rows it needs.
- **One-way?** The Rust and C interfaces can change during alpha. Once distributions ship a compatible series, the names, types, and behavior of the exported functions become expensive to change.
- **Probes**
  - *Confident (boundary)* — Does a borrowed Rust view and a row at a time copied for C meet the first hosts' needs, including a renderer with its own thread?
  - *Not confident (unsafe)* — May two small binding crates use audited unsafe Rust solely at the C boundary under D4? The alternative is to ship the Rust APIs first and defer C.
  - *Not confident (version)* — Should the libraries follow the console release during alpha, with an ABI revision for each incompatible change, or have a separate release cycle from the start?
- **Inversion** — A host can replace the terminal upstream of a frame or the renderer downstream of it. A program that only reads terminal output can leave rendering out altogether.

## Context

[Libghostty 1.0](https://mitchellh.com/writing/libghostty-1-0) separates terminal emulation from the application. Its [render state](https://lib.ghostty.org/vt/first-terminal.html) can outlive an individual update of the terminal. Its [compatibility policy](https://lib.ghostty.org/vt/stability.html) protects existing binaries. These are independent choices for vtium.

A disposable host used the default Rust crates on x86_64 Linux with Rust 1.99.1 at `a5bee396b`. It opened no terminal device.

| Experiment | Result |
|---|---|
| Feed `tools/conformance/corpus/cases/autowrap.bin` to a 10×4 terminal in chunks of 1, 7, and 51 bytes. | All three runs matched the four rows and cursor in `baselines/autowrap.txt`. |
| Send 17,000 status queries, each `CSI 5 n`, in one buffer. | The engine took 65,536 bytes and then zero. After a drain it took the remaining 2,464. All 68,000 reply bytes matched the expected repetitions of `CSI 0 n`. |
| Hold replies before sending the same buffer. | The queue filled with no bytes ready to read. Releasing the hold made 65,536 bytes available. |
| Render `AB─█` with the built-in 8×16 font and hidden cursor, first through a terminal and then through a hand-built line. | All 512 pixels matched. Replacing the final block with a space in the hand-built line broke the comparison. |
| Measure the default Rust `FrameCell` layout. | At 56 bytes per cell, a flat copy for 80×24 takes 107,520 bytes before copying any borrowed text. This figure describes one build. |

The hand-built line still used `vtium_term::Line`. The experiment proves that drawing can start without a terminal instance. A host still has to learn the engine's storage types.

## Decision

### D1. The host drives the terminal

The Rust interface in `vtium-term` creates a terminal with bounded dimensions and history, resizes it, accepts bytes, and exposes the cursor, modes, scrollback, visible rows, and output queue. The engine owns the parser and terminal state. The host owns the byte source, the connection back to the program, clocks, device input, and policy. The engine encodes key and pointer events for the modes in effect. A replay needs only byte buffers. The Linux host still opens the PTY, manages logins and VTs, and presents the display.

Each input call reports the number of bytes consumed and why it stopped. A host keeps the unconsumed suffix and services the indicated work before retrying. A stop can coincide with the last byte. The host can query outstanding work again without feeding more input.

| Stop | What the host does |
|---|---|
| End of input buffer | Read any output and supply more input when available. |
| Output queue full | Drain bytes in order. When a hold fills the queue, settle the pending size and release the hold. A drain alone can yield nothing. |
| Synchronized update ended | Give the display a chance to present the completed frame before parsing the next update. |
| Image work limit reached | Yield to other work and resume with the suffix. |
| Image request pending | Supply the checked result or report failure. The host owns the timeout. |

The host drains only as much as it can retain for delivery. A short write keeps the remainder ahead of later bytes. During a hold, input reports still go through. On release, held query replies follow in request order, with size reports resolved at release. The engine constructs replies under the [reply rule](../../architecture.md#determinism). A new session gets a new terminal and output queue.

Host requests, including changes to fonts or the display, require an explicit capability and a host decision. The default headless host declines them. A host with no image handler leaves that feature off. The default engine depends only on the parser and the shared frame types. Images and bidirectional text remain optional. Neither requires a Linux display in the engine.

### D2. Producers provide a view of the rows

A small Rust crate, `vtium-frame`, defines the read-only view and its value types. Both components depend on it. The engine adapts its screen to the view. The renderer reads the view without depending on `vtium-term`. An editor can supply rows from its own grid through the same interface.

A frame gives dimensions, cursor position and shape, and rows in display order. Each row supplies its line size and each cell's text, width, resolved foreground and background, underline color, attributes, and change flag. A wide character has a lead cell and a continuation. The producer resolves palette, selection, and text order once. The renderer owns glyphs, overhang, and decorations. Any coverage guarantee for a display class applies to the renderer with the same fonts and cell size, whichever engine supplies the rows.

A simple producer marks everything changed. Each incremental consumer keeps its own checkpoint and advances it only after a successful draw. A resize, lost buffer, or unknown checkpoint forces a full redraw. The renderer also accounts for the old and new cursor and glyphs that reach into neighboring cells. A consumer can always request the entire frame.

A borrowed view ends before the next mutation. A host drawing on another thread copies the required rows and text while it holds the view. Each mutable instance has one caller at a time. The libraries start no threads and make no callbacks into the host. Independent instances share no mutable terminal state.

The first public renderer handles text and a cursor. The console retains its paths for images, overlays, scaled runs, and scrolling until the view can represent each one faithfully. The adapter reports unsupported content if the requested view would lose information. The console changes over only when its existing baselines match.

### D3. The renderer writes to host memory

The CPU renderer writes XRGB8888 pixels to a caller's buffer with explicit dimensions, byte length, and stride. Each native word is `0x00RRGGBB`. The renderer checks the complete extent with checked arithmetic before writing. It accepts bounded rows, checks UTF-8, widths, continuation cells, and text lengths, and reports malformed input before drawing. The host can discard an interrupted frame and request a full redraw.

The built-in font works without a helper. For other faces the host supplies a validated glyph set. The console continues to load external fonts through its sandboxed helper (ADR-1200). The library opens no font path named by the stream. The compositor still copies and checks untrusted rows from a session process (ADR-1400). The Rust view carries no authority to map or trust shared memory.

### D4. The C interface copies at the boundary

The primary API is safe Rust. Each library has a thin Rust binding crate. `libvtium.so` exports `vtium_term_*` and `libvtium-render.so` exports `vtium_render_*`. The headers share the row definitions. An opaque handle belongs to the library that creates and frees it. No library frees another component's allocations. The C host copies rows and UTF-8 text into its own buffers, then passes those buffers to any renderer. Each cell names its text by offset and length, so copying the row preserves every reference. The host serializes access to the terminal until it has copied the last row and cursor. A short buffer reports the required capacity and leaves the row available. Draining the byte queue consumes exactly the bytes returned.

The caller supplies valid, live handles and accessible buffers for the stated lengths, with exclusive access to writable memory. The binding checks nulls, sizes, ranges, and integer conversions before constructing Rust references. The binding uses fixed-width integers for tags, size fields for extensible structures, and explicit statuses for invalid, unsupported, and incomplete operations. Rust layouts and unwinding never cross the boundary.

[Contributing](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#rules-for-the-code) currently permits unsafe code only in two crates. Before exporting any C function, the project must approve and document the two additional binding crates and their allowed sites. Each denies unsafe code by default and records the reason and safety argument at each exception. The engine, frame, and renderer keep `forbid(unsafe_code)`. The console and minspec build use Rust directly.

### D5. Installation and compatibility

During alpha the libraries follow vtium's tag and use its source and vendor archives. An offline build can stage each shared library separately under `DESTDIR`, with its own SONAME, header, pkg-config file, and license notices. The engine package pulls in no renderer, font, or console package. The renderer package works without the engine. The code uses the project's MIT license. Font and dependency notices follow the data and code each library includes.

Each library has an ABI revision independent of its release version. An incompatible change increments that revision and changes the SONAME. CI compares exported symbols, function signatures, field offsets, sizes, and constants against a reviewed baseline for each supported target. Within a revision it also runs a previously built consumer against the replacement library. The [provisional interface policy](../project/ADR-1510-vtium-s-formats-and-interfaces-are-provisional-and-each-says-what-an-older-vtium-does-with-a-newer-file.md) governs changes. A stable series needs a separate compatibility decision.

## Consequences

### Gaps at a5bee396b

| Decision | Existing support | Remaining work and evidence |
|---|---|---|
| D1 | `Terminal::input` returns a byte count. The engine exposes the reply queue and requests separately. | Report stops explicitly and support partial drains. Replay with split input, short writes, and held replies. Compare screen and reply bytes with tier 1. |
| D2 | `Screen::frame` borrows lines and tracks damage by age. `vtium-render` imports concrete engine types. | Separate the view. Exercise two consumers at different ages, a failed draw, and rows built with no dependency on the engine. |
| D3 | `Canvas`, `Mapped`, and the built-in strikes already work in memory. | Check foreign rows and buffers. Compare CPU pixels against tier 2 and test malformed wide cells and a short final scanline. |
| D4 | The library crates forbid unsafe code. | Review the binding boundary, exercise invalid arguments, and prove that a host can free the engine before drawing a copied row. |
| D5 | The console already ships offline source inputs. | Build consumers from the installed files outside the workspace. Check each dependency graph and demonstrate that the compatibility check catches a changed signature. |

## Alternatives Considered

- **Expose the current frame directly.** A host would have to construct engine lines and keep their storage alive. Changing the line tables would affect every producer.
- **Always copy the whole screen.** This makes threading simpler but imposes a second grid on small single-threaded hosts. Copying only where the host needs ownership keeps the existing console path viable.
- **Keep C bindings inside the platform crate.** This would couple a headless host to Linux integration. Isolating each binding keeps the unsafe surface small and independently reviewable.
