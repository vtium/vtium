# Embed the VTium terminal engine in Rust

A Rust application can run the terminal engine in memory. The host supplies bytes, reads the screen, and sends replies back to the child process. The engine tracks the cursor, text, colors, and modes between calls.

The library project is called libvtium. The Rust crate to use today is `vtium-term`. The separate renderer interface and a C library named `libvtium.so` are proposals. The Rust API can still change between revisions.

## Try the engine without a window

Run this example from the workspace root. It overwrites a progress message with a carriage return and prints the first two rows of the final screen.

```sh
printf 'Loading\rDone\033[K\r\nReady' | cargo run -q -p vtium-term --example headless | sed -n '1,2p'
```

```text
Done
Ready
```

The example reads a recording into an 80×24 terminal. It discards replies because there is no child waiting for them. The output contains text alone, so it loses color and cursor position.

A Rust project beside a checkout named `vtium` can add the engine to its `Cargo.toml` under `[dependencies]`.

```toml
vtium-term = { path = "../vtium/crates/vtium-term" }
```

The tests for `vtium-term` compile and run the Rust examples below.

## Feed bytes and read the screen

```rust
use vtium_term::{Glyph, Line, Terminal, Width};

/// A line's text: each cell's character, nothing for the right half of a
/// wide character, and the trailing blanks dropped.
fn text(line: &Line) -> String {
    let mut out = String::new();
    for &cell in line.cells() {
        match line.glyph(cell) {
            Glyph::Char(c) => out.push(c),
            Glyph::Cluster(s) => out.push_str(s),
            Glyph::Empty if cell.width() == Width::WideTail => {}
            Glyph::Empty => out.push(' '),
        }
    }
    out.trim_end().to_owned()
}

// A terminal of 20 columns by 3 rows, which keeps at most 100 lines of
// scrollback.
let mut term = Terminal::new(20, 3, 100);

// The bytes a program writes: a word, a carriage return and a line feed,
// and a second word in bold (SGR 1, then SGR 0 to end it).
term.input(b"Hello\r\n\x1b[1mworld\x1b[0m");

let screen = term.screen();
assert_eq!(text(screen.line(0).unwrap()), "Hello");
assert_eq!(text(screen.line(1).unwrap()), "world");

// The cursor's column and row, counted from 0: just after "world".
assert_eq!(screen.cursor(), (5, 1));
```

`Terminal::input` returns the number of bytes the engine consumed. The host keeps any remaining bytes for the next call. To find out why the engine stopped, the host can use `Terminal::input_step` instead. See [Handle a pause inside a read](#handle-a-pause-inside-a-read).

## Read the replies

A program asks the terminal questions with escape sequences, and the terminal answers by writing bytes back to the program. vtium-term keeps those answers until the host takes them and writes them to the program.

```rust
use vtium_term::Terminal;

let mut term = Terminal::new(20, 3, 100);
term.input(b"Hello");

// DSR 6 asks where the cursor is. The reply counts rows and columns from 1.
term.input(b"\x1b[6n");
assert_eq!(term.take_replies(), b"\x1b[1;6R");
```

## Handle a pause inside a read

A child program can group several screen changes into one synchronized update. When the update ends, the host gets a chance to display the frame before the engine reads another byte.

```rust
use vtium_term::{InputStop, Terminal};

let mut term = Terminal::new(20, 3, 100);
term.set_sync_enabled(true);
let bytes = b"\x1b[?2026hHi\x1b[?2026l!\x1b[6n";
let step = term.input_step(bytes);
assert_eq!(step.stop, InputStop::SyncEnd);
assert_eq!(term.screen().cursor(), (2, 0));

let rest = &bytes[step.consumed..];
assert_eq!(rest, b"!\x1b[6n");
assert_eq!(term.input_step(rest).stop, InputStop::Complete);
assert_eq!(term.drain_replies(2), b"\x1b[");
assert_eq!(term.drain_replies(64), b"1;4R");
```

The host keeps the unconsumed bytes and handles the stop even when the last byte ends the update. A single drain can split a reply. If a write accepts only part of it, the host sends the rest before draining more.

| When `input_step` stops | What the host does |
|---|---|
| `Complete` | Check for replies and wait for more input. |
| `SyncEnd` | Present the completed update before processing the remaining bytes. |
| `RepliesFull` | Drain ready replies. If the host holds replies during a resize, settle the size and release them. |
| `Font`, `LookTrial`, `Grid`, or `Display` | Take the request and decide whether to apply it before continuing. |
| `ImageRequest` or `ImageWork` with the `images` feature | Answer the pending image request or yield before starting another round of image processing. |

The host checks `input_blocked()` before retrying. When a reply queue is full or an image request awaits an answer, the same call can keep consuming zero bytes. The host waits for the event that clears the blockage.

## Connect a window to a shell

A desktop application owns the window, keyboard, clipboard, and child process. The shell runs on the slave side of a pseudoterminal (PTY). The application reads and writes the master side.

For example, a Qt application can use [QSocketNotifier](https://doc.qt.io/qt-6/qsocketnotifier.html) to notify the event loop when the master is readable. The host passes those bytes to `input_step`. It sends keyboard input and terminal replies back through the master, keeping pending writes in order.

When the window changes size, the host calculates how many rows and columns fit and updates both the terminal and the PTY. For a first widget, the host can paint cells from `screen()`. It needs the cell widths and colors as well as the text. A widget that paints later can copy the visible rows and cursor before the next input changes them.

## What belongs to the host

The engine handles terminal state in safe Rust. With default features disabled, its only direct runtime dependency is `vtium-parse`, which interprets the byte stream. A host can inspect that dependency tree from the workspace root.

```sh
cargo tree -p vtium-term --no-default-features -e normal
```

Consider a kiosk with a public screen and an operator's monitor. The Linux console [routes each keyboard and display](../heads.md#a-kiosk-with-an-operators-head) to the right group. On supported builds and kernels, a sandboxed process interprets output for each console. A shared renderer checks the screens it receives, while a privileged process manages devices and logins. See [Process isolation and its limits](../concepts/security.md) for the requirements and fallback behavior.

Two `Terminal` values in a desktop application keep separate screens. They still share the application's address space and permissions. The application chooses which window receives input, which requests it honors, and whether to isolate a session in another process. Embedding the engine alone grants no access to the console's devices.

## Where to go next

The [reference of vtium-term](https://vtium.github.io/vtium/api/vtium_term/) documents `Terminal`, `Screen` and `Frame`, the snapshot a renderer reads. [Conventions](conventions.md) gives the rules every crate's interface follows.
