# vtium-image-helper

`vtium-image` is the image helper (ADR-1101). vtium starts it as the session's user. The helper reads the files and shared-memory objects that a program names. It decodes PNG, zlib, and the formats that iTerm2's pictures arrive in. It does both for the console, which runs as root and does neither (ADR-1100 D7). It is its own binary, outside the minspec build, installed as `/usr/bin/vtium-image`. vtium opens it once when it starts, and starts every helper from that open file, as vtium-platform's `image_helper` module describes. This crate is the program's side.

| Path | What it is |
|---|---|
| `src/main.rs` | The program: its `--sandbox` and `--tmpdir` arguments, the socket on descriptor 3, the check that it has one thread, no-new-privileges, the seccomp filter, the hello, then the loop. |
| `src/serve.rs` | The helper's loop: one request at a time, a one-off worker forked for each, the long-lived stream worker and its pool of reply files for a stream of inline frames, each worker's checks of its own sandbox, the removal of a shared-memory object that held a valid picture, and the reply. |
| `src/job.rs` | One request as a worker carries it out: `open` before the worker locks itself in, `finish` after it; the bounded read, the inflate or decode, the conversion and the reply file written and sealed.; for a request with the frames flag, a GIF's frames each written into the reply file at its place as it is composed, the file cut to the first frame when the GIF comes back still. |
| `src/files.rs` | The file rules: the refused places, the temporary-file rule, the regular-file open through a path-only descriptor and `/proc/self/fd`, shared-memory names, and the removal of only the file that was checked. |
| `src/inflate.rs` | zlib through `miniz_oxide`, inflated as a stream that stops at its bound. |
| `src/decode.rs` | PNG through `png`, JPEG through `zune-jpeg` and GIF through `gif`, its first frame or every frame composed whole by the disposal method of the frame before it (ADR-1102 D1) under the request's frame bounds, each bounded by its header before a pixel is allocated, and the first bytes that choose among them. A palette PNG's palette is checked before `png` expands it, since `png` 0.18.1 panics on one that is not whole, and a JPEG whose first component is sampled less finely across than another is refused before `zune-jpeg` lays it out, since 0.5.15 sizes that component's rows wrongly and panics in its scalar IDCT. The check walks the segments as the decoder does, by their lengths up to the first start of scan, so it reads only the frame header the decoder reads, never one inside EXIF data or a color profile. Its tests also decode the two JPEGs in `tests/fixtures/jpeg/` that panicked `zune-jpeg` 0.4.21, the one that panicked 0.5.15, and the PNG in `tests/fixtures/png/` that panicked `png` 0.18.1, each found by a fuzz target, to a picture or a refusal; each fixture directory's README says where its files came from. |
| `src/sandbox.rs` | The helper's seccomp allow-list and its conditions, the worker's second filter, the third filter for kernels without landlock, the worker's landlock domain and the `Locked` proof that the lock returns, and the counts and probe a worker and the helper check a worker's sandbox with. The kernel probes and the landlock domain's builder come from vtium-sandbox, which the font helper shares, and this file gives the hello's number for each reason the kernel gives. |
| `src/channel.rs` | Packets with descriptors on a socket pair, and the outcome a worker sends the helper. |
| `src/fork.rs` | The one module that holds `unsafe`: taking descriptor 3, asking whether a descriptor is open, and forking a worker. A reviewer of any change to it audits it line by line. |
| `src/bounds.rs` | The helper's named constants. |
| `tests/helper.rs` | The gate of ADR-1101 D9: the real program, started by vtium-platform's real host under its filter, sent every kind of request, each reply checked, so a worker that finds its sandbox wrong fails it; a stream of inline frames served by one stream worker, and frames from shared memory served by one-off workers; a larger budget replacing the helper; the JPEG that panicked `zune-jpeg` 0.5.15 refused before any decoder panics; and the requests and streams again with landlock hidden, as on a kernel without it, where each worker adds its third filter and the helper must count it. Built with the test-only feature `planted-decoder-panic`, which no release build turns on, it also panics the PNG decoder of a one-off worker and of the stream worker on a request whose bytes start with `decode::PLANTED_PANIC`, and sees each answered `CORRUPT` with no crash counted, the helper end with status 0 after a reply that says so, and a new helper serve the next request. Run it with `cargo nextest run -p vtium-image-helper --features planted-decoder-panic`, and with `--release` for the abort on a panic that ships. |
| `tests/panics.rs` | The worker's panic hook in a forked child: a panic inside `decode::in_decoder` answered with a `CORRUPT` outcome marked as a decoder's panic and the exit status `serve::EXIT_PANICKED`, and a panic outside it answered with nothing. |
| `tests/filter.rs` | The filters in a child: calls outside the list answered ENOSYS, among them a Unix socket pair of any type but the sequenced-packet one, a fork that makes a sibling or a new namespace, and setting the descriptor limit; a worker that cannot start a process, make a memory file, make a socket pair or, under its third filter, open a file; a worker past its last filter, on a kernel with landlock and on one without, that cannot add a filter; a worker locked in that reads what it holds and opens nothing; and the attacks on a `sleep` the test starts that the filter's conditions and the domain's scope stop, a descriptor's signals pointed at it and its limits changed, with executable memory refused. |
| `examples/streams.rs` | The measurement of ADR-1101 D4's three ways to serve a stream, from which the maintainer chose the stream worker. |
| `fuzz/` | A fuzz target for each decoding path, in its own workspace ([fuzz/README.md](fuzz/README.md)). |
| `build.rs` | Declares the `fuzzing` configuration cargo-fuzz builds the crate with. |

`cargo test -p vtium-image-helper` runs every test, the real program included.

## How a request runs

The helper takes a request from vtium on descriptor 3. A request is one packet in the wire that vtium-image's `decode::wire` encodes, with a sealed memory file for inline bytes. The helper exits on a request that `decode_request` refuses. Most requests are not frames of a stream. For each of those, the helper makes a socket pair and the reply's memory file, and forks a one-off worker.

The worker then takes these steps in order:

1. It checks that vtium's socket is closed in it.
2. It adds its second seccomp filter, and checks that it runs under one more filter than the helper.
3. It installs its panic hook, which keeps a copy of its channel on a descriptor above 3.
4. It opens what the request names, under the file rules, and removes a temporary file.
5. It enters its landlock domain. On a kernel without landlock, it adds its third filter instead.
6. It checks that it can no longer open a directory.

The types enforce that order. `sandbox::lock` returns a `Locked` proof, which nothing else in a normal build makes. `job::finish`, the inflater and each decoder take that proof, so code that inflates or decodes before the lock does not compile. Unit tests and the fuzz targets decode in-process with no sandbox. They make the proof with `Locked::unsandboxed`, which exists only under `cfg(test)` and `cfg(fuzzing)`.

The worker then reads, inflates or decodes. It converts the picture into the store's premultiplied format through vtium-image's one conversion. A picture of kitty's palette formats, `f=8` and `f=16`, is the one exception, because only the console knows the terminal's colors. The worker returns each of its pixels as four bytes: the palette index, its alpha (255 for `f=8`), and two zero bytes. It writes the reply file with `pwrite`, and seals the file against shrinking, growing and writing. It then sends its outcome. The helper replies as soon as the outcome is in, and reaps the worker after. A hostile file can make a decoder crate panic, and the release build aborts on a panic. So each call into `png`, `zune-jpeg`, `gif` or `miniz_oxide` runs through `decode::in_decoder`, and the worker's panic hook answers a panic inside one of those calls with a `CORRUPT` outcome, the answer a file the decoder refuses gets, marked as a decoder's panic, and ends the worker with status 3, `serve::EXIT_PANICKED`. A panic is the decoder's own check firing, so it says the file is bad, and the console counts no crash. The worker shares the helper's address layout, though, and a file that corrupted memory before the check fired may have learnt something of it, so the helper serves no more requests from that layout. It reaps the worker before it replies. When the worker ended with status 3, the reply says that the helper ends, the helper exits with status 0 once the reply is out, and vtium stops the helper as soon as it reads that reply and starts a new one for the next request. One rule covers every decoder, at the cost of one new helper for each picture that panics one. A panic anywhere else in the worker goes on to the default hook and ends the worker without an outcome. A worker may be killed by a signal, or may end without an outcome, as a worker that finds its sandbox wrong does. The helper then exits with status 1, which vtium counts as a crash, even when the reply has already gone out. The helper exits with status 0 only when it idles out, when vtium closes its socket, or after a reply that says it ends.

vtium-image's kitty handler sends the helper a discard for the shared-memory object of a `t=s` command it refuses, as tier 1's goldens record. The helper answers the discard OK and leaves the object in place, because ADR-1101 D5 removes an object only after the helper has read a valid picture from it.

Every crate that reads a program's bytes is pure Rust. The maintainer approved these crates for this program only (2026-11-01):

- `png`, which inflates through `fdeflate`, and pulls in `flate2` and `miniz_oxide` for its encoder alone;
- `miniz_oxide`;
- `zune-jpeg` on `zune-core`;
- `gif` on `weezl`;
- `landlock` and `seccompiler`, for the sandbox. `landlock` comes through vtium-sandbox, vtium's own crate of the kernel probes and the landlock domain that the two helpers share.

The lockfile holds `flate2` at 1.1.9, the last version that builds on `miniz_oxide` 0.8, so one inflater is in the tree.

## The sandbox

vtium starts the helper as the session's user (ADR-1101 D2, D3). The helper starts with an empty environment, no new privileges, no capabilities, and its memory cap. The largest file it may write is set to the budget. It has a session of its own, and only descriptors 0 to 3. Before it reads a request, the helper installs its seccomp allow-list. Any call outside the list answers ENOSYS, so a C library that tries a newer call falls back to an older one.

Some calls are allowed only with some arguments:

- `socketpair` for Unix sockets of the sequenced-packet type. So no process of the helper makes a datagram socket that could send to `/dev/log` by path.
- `clone` without `CLONE_PARENT` or any `CLONE_NEW*` flag.
- `setrlimit` and `prlimit64` for every limit but the descriptor limit of 64 that vtium sets. They can still read that limit.
- `prctl` for no-new-privileges, `seccomp` for installing a filter, and `prlimit64` for the calling process itself.
- `mmap` and `mprotect` without `PROT_EXEC`.
- `fcntl` for reading and setting a descriptor's flags and status flags, never `O_ASYNC`. It is also allowed for seals, and for a close-on-exec duplicate.

A worker taken over therefore cannot point a descriptor's signals at another process with `F_SETOWN`. It cannot change another process's limits, or make memory executable. `seccompiler` builds filters for `x86_64`, `aarch64` and `riscv64` only. So the armv7 helper installs none, and says so in its hello, which vtium logs once a boot. The maintainer accepted landlock alone on armv7 (2026-11-02).

Each worker adds a second filter. That filter answers EPERM to forking, starting a program, making a memory file and making a socket pair. The worker enters a landlock domain once it holds the descriptor it reads. The domain handles every filesystem right that the kernel's landlock knows, and grants none. From landlock version 4, it refuses binding and connecting TCP sockets. From version 6, it is scoped against two things: signalling any process outside it, and connecting to an abstract Unix socket made outside it.

On a kernel without landlock, the worker adds a third filter instead. That filter refuses `open`, `openat`, `openat2` and `unlinkat`, and the hello tells vtium that landlock is missing. A worker's last filter also refuses `seccomp`, so the worker can add no filter after it. The last filter is the second where the kernel offers landlock, and the third where it does not. On armv7 the domain is the only layer. So a worker there, on a kernel without landlock version 6, can still signal its account's processes.

Each worker checks its own sandbox before it reads anything. It exits without an outcome when the check fails. The check has three parts:

- vtium's socket, descriptor 3, is closed;
- the worker runs under one more seccomp filter than the helper, counted from `/proc/self/status`;
- once locked in, the worker cannot open `/`, wherever the kernel offers landlock or the third filter is in force.

Each outcome also says whether the worker could open `/` as it answered, probed apart from the lock. Before it reaps the worker, the helper reads the filters that the worker runs under, from the worker's `/proc/<pid>/status`. They must be the helper's own and the worker's second, and on a kernel without landlock its third. The helper exits as on a crash when either the probe or the filters are not what it expects. So a worker whose lock or second filter was skipped altogether fails too. `tests/helper.rs` therefore fails when any of these controls is removed.

**A kernel without seccomp filters.** When the helper's filter fails to install, the helper reads `/proc/self/status` and the kernel's release from `uname` (`vtium_sandbox::kernel_lacks_filters`). A kernel built without seccomp writes no `Seccomp:` line from Linux 3.8 on, and one built without seccomp filters writes no `Seccomp_filters:` line from 5.9 on. On such a kernel the helper goes on without seccomp, as on armv7, and its workers add no filters either. They still enter their landlock domain where the kernel offers landlock. A kernel that offers the filters and refuses the helper's still ends the helper before its hello, and so does a status the helper cannot read. `tests/helper.rs` refuses the helper's filter with a filter of its own and sees the helper end (ADR-1101 D9).

**The sandbox off.** vtium.conf's `helper-sandbox=off` reaches the helper as `--sandbox=off`, which vtium-platform's `Program::sandboxed` adds. The helper then installs no filter, and each worker adds neither its second nor its third filter and enters no landlock domain. A worker then skips the two checks that have nothing to check: that it runs under one more filter than the helper, and that it cannot open `/`. The helper expects no filter beyond its own count when it reads a worker's status. The rest stays: the account, no capabilities, no-new-privileges, the empty environment, the limits and the file rules. So do the sealed memory files, the check that vtium's socket is closed in each worker, and vtium's checks of every reply. A helper started without the option, or with `--sandbox=on`, sandboxes itself in full. `tests/helper.rs` sends every kind of request and a stream to a helper with the sandbox off (ADR-1101 D9).

The kernel keeps the filter count, and a process cannot remove a filter. The worker's last filter refuses adding one. So once that filter is in, the count can neither fall nor rise, even in a worker that has been taken over. What a worker reports of itself proves only that vtium's code took each step, in a run that the worker still controls. A worker that a hostile picture has taken over can report anything (ADR-1101 D10).

The file-size cap bounds each memory file that the helper and its workers fill, which the memory cap does not count. Workers can make neither memory files nor sockets. So a worker taken over can fill only the reply file it was handed, and the send buffer of its channel to the helper. A helper parent taken over could make memory files bounded only by its descriptor limit. But the parent reads no picture's bytes: it reads only vtium's requests and its workers' outcomes.

## Streams, and the measurement

ADR-1101 D4 names three ways to serve a program that re-sends a picture for each frame:

1. a fresh worker and reply file for each frame;
2. a fresh worker for each frame, writing into a small pool of reply files faulted in once;
3. one long-lived worker for the stream.

`examples/streams.rs` measured all three on 2026-11-02 on the maintainer's desktop, an AMD Ryzen 9 9950X3D on Linux 7.2.14. It went through the real request path, with the worker's filter and landlock domain. It ran 40 frames a case at 1366x768, and 20 at 7680x2160. The figures are the median milliseconds a frame:

| Size | Frames | (1) fresh | (2) pool | (3) stream | (2) over (3) |
|---|---|---|---|---|---|
| 1366x768 | raw `f=32` from shared memory | 2.78 | 2.49 | (not served) | |
| 1366x768 | inline `f=32,o=z` | 13.35 | 13.27 | 11.82 | 12% |
| 1366x768 | inline PNG | 7.45 | 7.21 | 5.71 | 26% |
| 7680x2160 | raw `f=32` from shared memory | 35.35 | 39.02 | (not served) | |
| 7680x2160 | inline `f=32,o=z` | 202.64 | 194.83 | 189.12 | 3% |
| 7680x2160 | inline PNG | 97.53 | 92.35 | 88.82 | 4% |

Over four runs, the pool came within 2 to 6 percent of the stream worker at 7680x2160. It came within 11 to 14 percent on zlib frames at 1366x768. On PNG frames at 1366x768, it was 23 to 26 percent over the stream worker, about 1.5 ms a frame. That cost is the fresh memory each new worker faults in for its decoder. The maintainer chose the stream worker for inline frames. The maintainer accepted that a hostile frame can reach the later frames of its own stream: "if someone wants to break the parser, that's on them" (2026-11-02). Frames from shared memory gained nothing from the pool at 7680x2160, so they take a fresh worker and a fresh reply file each. ADR-1101 D4 also names the ARM board and tier 3's guest, which are not measured yet.

Once `STREAM_AFTER` inline requests in a row carry the same flags and picture size, the helper forks the stream worker. It keeps `REPLY_POOL_FILES` reply files of that size, sealed against shrinking and growing only. The stream worker writes each later frame into the next file. The reply says that the file is pooled, and the console reads it with `pread`. The pool's size comes from the width and height that a worker reported. So the helper makes the pool only within the request's largest width, height and `max_bytes`.

A frame may decode to more or fewer bytes than the pooled file holds. That frame writes nothing, ends the stream, and runs again as a one-off with a fresh file. A frame of another width and height, but with the same number of bytes, fills the pooled file and replies its own size. The stream ends in three cases: on a request that does not match, before that request is served; on any outcome but a picture; and after `STREAM_IDLE_MS` with no request. The helper then closes the stream worker's channel and reaps it. A stream worker that does not exit holds the helper until vtium's reply timer stops it.

## Known limits

- **JPEGs whose first component is sampled less finely across than another.** `zune-jpeg` 0.5.15 lays such a frame out wrongly and panics, so the helper refuses it as `CORRUPT` before the decoder reads its pixels. A few valid files have that layout, such as Go's `image/testdata/video-001.q50.121121.jpeg`, whose components are sampled 1×2, 1×1 and 2×1. vtium shows none of them until it moves to `zune-jpeg` 0.5.16, whose release candidates carry the fix (zune-image pull request 374), once 0.5.16 is stable.
- **No SIMD in the JPEG decoder.** The helper builds `zune-jpeg` without its default features, so its `x86` and `neon` paths, the AVX2 and NEON IDCT, upsampling and colour conversion, are left out, and the crate builds under `forbid(unsafe_code)`. Every JPEG takes the scalar paths.

## Left to the binary

- **Ending a stream when the console's foreground program changes.** The helper cannot tell programs apart. So any program in the console's session whose frames match continues a stream (ADR-1101 D4). The binary knows the pty's foreground process group, and could stop the helper when that group changes, which ends the stream. A program that starts after a hostile one would then never send its frames to the hostile frame's stream worker.

## Left to the tier 3 work

ADR-1101 D10's test of the pre-login refusal end to end, through a terminal, its pty and the real helper, needs the real console, and the tier 3 work carries it. This crate's gates test the helper's side, and vtium-platform's tests test the refusal of file media before login.

## Bounds

| Bound | Value | What it bounds | Source |
|---|---|---|---|
| `HELPER_IDLE_MS` | 60,000 | Milliseconds the helper waits for a request before it exits | ADR-1301 D2's idle interval, the font helper's |
| `STREAM_AFTER` | 3 | Matching requests in a row that make a stream | ADR-1101 D4 |
| `STREAM_IDLE_MS` | 1,000 | Milliseconds with no request after which a stream ends | ADR-1101 D4 |
| `REPLY_POOL_FILES` | 2 | Pooled reply files a stream keeps | ADR-1101 D4 |
| `SHM_NAME_MAX` | 255 | Bytes of a shared-memory name without its leading `/` | The kernel's `NAME_MAX` |
| `PNG_WORK_MAX` | 64 MiB | Bytes the PNG decoder may allocate beside the picture, below the request's `max_bytes` | The png crate's default |
