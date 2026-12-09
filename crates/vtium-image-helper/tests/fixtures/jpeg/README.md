# JPEGs that panicked `zune-jpeg`

The JPEG tests in `src/decode.rs` decode each of these and require a picture or a refusal. Each is a crash input the `jpeg` fuzz target (`fuzz/fuzz_targets/jpeg.rs`) found, starting from the seeds in `fuzz/seeds/jpeg/`. The first two were found on 2026-11-02 against `zune-jpeg` 0.4.21 and minimized with `cargo +nightly fuzz tmin`. The third was found on 2026-12-09 by CI's fuzz run on the alpha.15 stage pull request, against `zune-jpeg` 0.5.15, and is kept as it was found, so that it starts with the bytes the any-image path takes for a JPEG; `fuzz/seeds/jpeg/` keeps it too. vtium wrote them; nothing here comes from another project.

| File | Bytes | The crash it caused | Found from |
|---|---|---|---|
| `idct-overflow.jpg` | 197 | An addition overflowed in the scalar IDCT, `src/idct/scalar.rs` line 128, during progressive decoding; a panic where overflow is checked, as in tests and the default fuzz build | `crash-9b534abaedb0331b5fdd4ef16d54cfcc007e6fd5`, 553 bytes |
| `upsample-assert.jpg` | 221 | `assert_eq!` on a horizontally subsampled component's buffer sizes, `src/worker.rs` line 412; a panic in every build | `crash-948d8f54c4d71b9596f8c5610d0bb6db5c70548a`, 254 bytes, found with `-O` |
| `first-component-narrower.jpg` | 539 | A slice past a row buffer in the scalar IDCT, `src/idct/scalar.rs` line 36, in 0.5.15: the frame's first component has a horizontal sampling factor of 1 and its third a factor of 2, and 0.5.15 sizes the first component's rows as if 1 were the largest; a panic in every build | `crash-0ab4adeb49611b5706f751c944dc8a5b2b60ffbc` |

`zune-jpeg` 0.5.7 moved the scalar IDCT to wrapping arithmetic, and 0.5.15, which the helper links, no longer makes the assertion. 0.5.15 still sizes the rows wrongly, so `decode::jpeg` refuses a frame whose first component is sampled less finely across than another before the decoder lays it out. The upstream fix, pull request 374 of zune-image, sizes the rows from the largest factor among all the components and is in the 0.5.16 release candidates, with no stable release yet.
