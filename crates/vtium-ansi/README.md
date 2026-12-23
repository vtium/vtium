# View BBS pictures with vtium-ansi

From the workspace root, run `cargo run -p vtium-ansi -- picture.ans`. Use the arrows to scroll, Page Up and Page Down to move a screenful, and Home or End to reach the first or last row. With several files, n and p change pictures. Press q or Esc to return to the shell.

The interactive viewer opens regular files. If the terminal reports that the alternate screen is in use, the viewer leaves it alone and exits. For a named pipe, scrollback or an SSH session, use `vtium-ansi --print picture.ans`. Here is a small picture you can make with Bash.

```sh
printf '\033[1;31;44m\260\261\262\033[5m\333' > shades.ans
cargo run -p vtium-ansi -- --print --width 4 shades.ans
```

The shades are bright red on blue. The solid block blinks. With `--ice`, its background becomes bright blue and it stands still. A solid block covers its background.

## How the file becomes text

The viewer reads PC code page 437. It plays cursor movement, erases and colors into a grid and shows the last frame. Writing the last column immediately moves to the next row. A line feed keeps the column. The viewer skips music and builds its own terminal commands. It never copies a file's commands to the screen.

A [SAUCE record](https://www.acid.org/info/sauce/sauce.htm) supplies the width, the font and the initial choice of blink or bright backgrounds. Without a record the defaults are 80 columns, IBM VGA at 9×16 and blink. Use `--width N` to choose a different width for files without a record. Use `--verbose` for dimensions and skipped commands. The viewer reports the last picture when you leave. With `--print`, it reports each file. The viewer reports the aspect ratio but keeps square pixels.

A file can hold up to 4 MiB. The picture can grow to 1,000 columns and 10,000 rows. The viewer also counts the full width of every row it allocates or erases. After 67,108,864 cells of that work it stops and shows the picture so far. See [the viewer decision](../../docs/architecture/term/ADR-1010-ansi-art-from-the-bbs-days-is-shown-by-vtium-ansi-a-viewer-that-converts-each-file-into-the-text-and-colors-vtium-already-draws.md).

## Fonts on a vtium console

When vtium answers the font query, the viewer asks for a font set and restores the previous font on exit. Use `--font NAME` to choose a set yourself. Printing leaves the font alone. A terminal without font switching draws the picture with its current font.

The optional package needs the console's Unifont layer and the VGA 9×16 face from vtium-fonts. The other three faces come from VileR's [Ultimate Oldschool PC Font Pack 2.2](https://int10h.org/oldschool-pc-fonts/). The font helper reads only active files. Run `vtium config active` to check all four Px437 paths if lines have gaps. The package installs its own activation list for the three faces it supplies. The administrator can override that list in `/etc/vtium/batch.d/vtium-ansi.conf`.

To stage the package, build with `cargo build --locked --release -p vtium-ansi`. Set `BIN` to the absolute path of the resulting program, `PX437` to the directory containing the three TTF files and `LICENSE_FILE` to the pack's CC BY-SA 4.0 license text. Use an empty directory for `DESTDIR`.

```sh
make -C crates/vtium-ansi stage DESTDIR="$DESTDIR" BIN="$BIN" PX437="$PX437" LICENSE_FILE="$LICENSE_FILE"
```

The package manager must install the staged files as root. The console ignores font sets or lists that fail its ownership checks. The staging target verifies the three font files against `fonts.sha256`. It includes their attribution and license. It creates no distribution package and runs no installer.

## Checks

`cargo test -p vtium-ansi` exercises the grid, output bytes, scrolling, signals and font restoration. [The fuzz target](fuzz/README.md) tests the parser and the controls that reach a row.
