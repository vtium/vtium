# View ANSI art on a Linux console

An old bulletin board system (BBS) picture can look scrambled when you print the file directly. The artist often uses DOS characters for shading and moves the cursor back over earlier rows to draw a border.

The optional `vtium-ansi` viewer reads PC code page 437 and builds the picture in a grid. You see the last frame. The viewer sends its own text and colors to the terminal and skips music and other unsupported commands.

## Try a picture

From the root of the source tree, build the viewer and make a small sample with Bash. The sample uses three shades of red on blue and a blinking letter.

```sh
cargo build --locked -p vtium-ansi
printf '\033[1;31;44m\260\261\262\033[5mA' > shades.ans
cargo run -q -p vtium-ansi -- --print --width 4 shades.ans
cargo run -q -p vtium-ansi -- --print --width 4 --ice shades.ans
```

In the second printout, the letter stands still on a bright blue background. This use of the blink bit for a bright background is called iCE color. Some terminals ignore blinking, so look at the background to see the difference.

The commands below assume you have `vtium-ansi` on your path. From a checkout, replace `vtium-ansi` with `cargo run -q -p vtium-ansi --`.

## Browse a collection

```sh
vtium-ansi ./*.ans
```

| To do this | Press |
|---|---|
| Move one row or column | An arrow key |
| Move a screen at a time | Page Up or Page Down |
| Return to the top left or reach the last row | Home or End |
| Open the next or previous file | n or p |
| Return to the shell | q or Esc |

The interactive viewer needs a terminal and regular files. Use `--print` for a named pipe, for scrollback, or to save the result. Printing keeps your current font.

```sh
vtium-ansi --verbose --print picture.ans > picture.txt
```

The file contains UTF-8 text and escape sequences for color. The dimensions and diagnostics go to standard error. Printing to a terminal clips each row to the terminal width. Redirecting to a file keeps the full row.

## When the picture looks wrong

**The sides do not line up.** Check the dimensions with `--verbose`. A SAUCE record at the end of a file can give the original width, font, and color settings. Without that record, the viewer assumes 80 columns. Try `vtium-ansi --width 132 picture.ans` for a wider original. The width can be 1 to 1,000 columns. A valid SAUCE record takes precedence.

**Parts of the picture blink.** Try `--ice`. A SAUCE record can also select bright backgrounds. The viewer reports the aspect ratio but keeps square pixels.

**Lines have gaps.** On a vtium console, try `vtium-ansi --font ansi-ibm-vga-9x16 picture.ans`. The viewer asks for a font set only if the terminal tells it which set to restore on exit. A source build of the executable alone leaves the fonts on your system unchanged.

The viewer's font sets cover VGA at 9×16 and 8×16, and EGA at 8×14 and 8×8. Use `vtium config active` to check the Px437 font files. See [Choose a font](fonts.md) for help with font sets.

**A file stops early.** The viewer rejects files larger than 4 MiB. It shows the picture so far if the grid reaches its row or work limit. The limits are 10,000 rows and 67,108,864 cells counted across row allocations and erases. Repeated erases can reach the work limit even in a small picture.
