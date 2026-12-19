# How VTium is judged

A terminal can put the right character in the right cell and still render it incorrectly. vtium tests the terminal state and the resulting pixels separately. Tests that replay a session or render a screen compare the result with a **baseline**, a saved example of the expected output.

| Check | What it tests |
|---|---|
| Unit tests | Individual functions and components in each crate |
| [Tier 1](https://github.com/vtium/vtium/blob/main/tools/conformance/README.md) | The screen and replies after replaying a stream of bytes, plus probes for specific capabilities |
| [Tier 2](https://github.com/vtium/vtium/blob/main/tools/tier2/README.md) | The pixels in a frame rendered into memory |
| [Tier 3](https://github.com/vtium/vtium/blob/main/tools/tier3/README.md) | The installed console on a virtual terminal inside a QEMU/KVM guest, including screen captures, binary size, and memory use |
| [VT review](../vt-review.md) | What the maintainer sees and can do on a physical console |

A reviewer who didn't write the change checks each new tier 1 case against its cited specification. The maintainer decides cases the specifications leave open and reviews image baselines by eye. Baseline changes get their own commits.

A mismatch against an approved baseline normally fails the test. Exceptions have to be recorded with the expected difference or marked as pending. The tools also report differences against unapproved baselines, but those differences do not fail the run. See [How vtium is judged](https://github.com/vtium/vtium/blob/main/tools/AGENTS.md#how-vtium-is-judged) for the commands.

## How a pixel difference is flagged

Tier 2 compares each drawing with its baseline one pixel at a time. A pixel matches only when its red, green and blue values all equal the baseline's. Unless a screen has a tolerance file beside its baseline, one pixel that differs fails the case. A tolerance file can allow a set number of pixels to differ by up to a set amount, and it can mask a rectangle out of the comparison. A difference within the tolerance is reported as `near`, and the case passes.

Here the test changes `notes.txt` to `notas.txt` in the input for the `small-320x240` screen. Only three pixels change in the 8×8 font. The first three images magnify the affected row eight times.

![The baseline: the word notes.txt in white on black, from the directory listing of the 320×240 screen, in an 8×8 font.](../figures/concepts-judged-golden-crop.png)

*Expected output*

![vtium's drawing with the planted change: the same row now reads notas.txt.](../figures/concepts-judged-actual-crop.png)

*Actual output*

![The diff image tier 2 writes: the row dimmed to dark gray, with three pixels of the fourth letter painted bright red.](../figures/concepts-judged-diff-crop.png)

*Difference* — tier 2 dims the image to a third of its brightness and marks changed pixels in red. Masked areas appear blue.

![The whole diff image at its real size, 320×240 pixels: the dimmed screen with three red pixels in the fourth row that are hard to see.](../figures/concepts-judged-diff.png)

At the original size, the three red pixels in the fourth row are easy to miss.

Tier 2 fails the case, so `make tier2` fails. Its output names the case in one line: `fail small-320x240: 3 pixel(s) differ, max channel delta 229`. The run writes vtium's drawing to `tools/tier2/out/actual/`, the diff image to `tools/tier2/out/diff/`, and a report to `tools/tier2/out/report.json`. The report gives each failed case's count of differing pixels, its largest difference in any one color channel, and boxes around the regions that differ. CI's tier 2 job keeps the report and the images of every pull request. The same planted change also failed `small-320x240-1bit` and `vitrified-320x240`, the two other screens drawn from the same bytes.

Tier 3 compares its screenshots with the same rules and the same verdicts. For each case that differs, it writes a full-size diff image beside the screenshot, as `target/tier3/run/VARIANT/CASE.diff.png`. It also writes a thumbnail in which each block that holds a differing pixel is red, so that a single pixel stays visible at thumbnail size. Its report is `target/tier3/report.json`.

To make these pictures again, change `notes.txt` to `notas.txt` in the `ls` line of `SMALL_40` in `tools/tier2/src/screens/small.rs`, run `make tier2`, and crop the images it writes as [the figures' notes](https://github.com/vtium/vtium/blob/main/docs/figures/README.md) describe.

A table in the decision records lists each mode and feature vtium supports, ignores or refuses, and [modes.md](../modes.md) lists the modes with their tests. A test that drives a row's behaviour carries the row's id in a tag. A script checks that the tags and the tables agree. So each row shows the tests that judge it, and a row with no test shows that nothing judges it yet.

[How vtium is built](how-vtium-is-built.md) explains why the judge comes before the code.
