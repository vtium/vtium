# vtium-gpu

This crate joins vtium-render's GPU path to vtium-platform's GL context. vtium-render draws every frame on the GPU through its `Gl` trait, and vtium-platform holds the GL context and every unsafe call to GL. Neither crate depends on the other, so `PlatformGl` implements the trait over the context here (ADR-1303 D7). The console draws each head's frames through it when `hwaccel` is on. vtium-config draws the Effects tab's picture of a vtlook's spatial filters through it too, in its own process (ADR-1304 D11). So the picture comes from the same code as the console's frames.

`PlatformGl` sends every call through vtium-render's `Ledger` before the call reaches the context. The ledger makes the same checks as vtium-render's stand-in GL. It refuses a handle that was freed or that another context made, a size past the GPU's limits, and an input the program lacks, before the call reaches GL. The adapter keeps each program's uniforms where the driver put them, so a draw sets its inputs without asking the driver each time. Every error the context reports passes through one place. A lost context or an out-of-memory error marks the ledger's context lost there, and every later call is refused before it reaches GL (ADR-1303 D9).

With the `filters` feature, `chain` turns a vtlook's spatial filters into the chain of shader pieces that vtium-render's pipeline draws a frame through. It works out each shader's reach at one display's size (ADR-1304 D3). A reach it cannot work out, and a chain past a cap, are errors of the vtlook's checking stage (ADR-1304 D6). A filter that has no shader file, such as `crt`, has no piece. The console builds each display's chain with it, and vtium-config builds the picture's chain the same way.

The crate forbids unsafe code and denies the determinism lints, as vtium-render does. It depends on vtium-render and vtium-platform, each with `gpu`, and, with `filters`, on vtium-settings for the vtlook reader's types. Only builds with `gpu` link it, so the minspec console leaves it out.

| Path | What it is |
|---|---|
| `src/lib.rs` | The crate's documentation and its public names. |
| `src/adapter.rs` | `PlatformGl`, the adapter of vtium-render's `Gl` trait over vtium-platform's context. |
| `src/adapter/tests.rs` | The adapter's tests on Mesa's llvmpipe: a draw's inputs and quads reach the program, a shader the driver refuses is a compile error with its log, and a lost context or out of memory fails every later call. |
| `src/chain.rs` | With `filters`: `chain`, a vtlook's spatial filters as the pipeline's chain at one display's size. |
| `src/words.rs` | What the crate says: the reason the adapter refuses a texture, and the errors of a chain. |
| `examples/boing_bench.rs` | The Boing benchmark: a frame shaped like vtium-demo's Boing, a new opaque kitty picture each frame scaled over a grid of text, drawn on the GPU path on llvmpipe. It prints the time a frame takes, the part spent inside the GL and the renderer's own, and the draws and quads it sent. `make boing-bench` runs it. |
| `examples/scroll_bench.rs` | The GPU scroll benchmark: the frame after a scroll, a scroll inside margins or on the alternate screen, IL, DL, and one or every row rewritten, drawn on the GPU path on llvmpipe at 1024×768 and 1920×1080. It prints the time a frame takes, the part spent inside the GL and the renderer's own, and the draws and quads it sent. `make gpu-scroll-bench` runs it. |
| `examples/pointer_bench.rs` | The pointer benchmark: a move of the mouse pointer at 1920×1080 with the built-in vtlook, over a grid of text, on the CPU path, on the GPU path on llvmpipe, or on the GPU behind a render node. It prints the time a move's frame takes and the pixels its damage covers (ADR-1304 D7). Run it with `cargo run --release -p vtium-gpu --example pointer_bench -- cpu`, `gpu` or `gpu /dev/dri/renderD128`. |
| `examples/timed/mod.rs` | The GL wrapper both benchmarks use to time each call and count the draws and quads. |
| `tests/copy.rs` | The move pass's copy on llvmpipe: a rectangle copied between two upright frames, and a band moved up or down through a scratch strip in one piece or in several, land where vtium-render's stand-in GL puts them. |
| `tests/moves.rs` | The move pass on llvmpipe: after random scrolls, scrolls inside margins and on the alternate screen, IL, DL, reverse indexes, writes and pictures, with the pointer's arrow over the rows, each frame on the GPU path is the CPU path's whole redraw byte for byte, at the four turns. |

The feature `test-hooks` adds `PlatformGl::ledger`, which the console's tests read to count what the context holds. Only a dev-dependency turns it on.

The tests need Mesa's EGL and llvmpipe: `libegl1`, `libegl-mesa0` and `libgl1-mesa-dri` on Debian and Ubuntu, `mesa` on Arch. The console's own tests in `crates/vtium/src/gpu.rs` and `crates/vtium/src/gpu/` draw frames through the adapter on llvmpipe, and tier 2's `@gpu` cases draw every screen through it (`tools/tier2/README.md`). vtium-config-core's `specimen` tests draw the Effects tab's picture through it.
