# vtium's tier 3 goldens

Every golden here is vtium's own: a capture of vtium that the maintainer has reviewed, or one listed in `../provisional.tsv`, which judges nothing until the maintainer reviews it. The maintainer has reviewed every golden here but those that `../provisional.tsv` lists. The last ones reviewed, on 2026-11-24, are the four panic goldens of `heads-closed-broken` and `heads-policy-typo`, whose second line now says that no display head can run. Tier 3 began with goldens copied from an earlier harness that judged another console (`../README.md`, The copies), and ADR-1503 D1 made them vtium's. Each copied golden that vtium did not draw pixel for pixel has been replaced by vtium's capture in a commit of its own, and the copied goldens that vtium draws pixel for pixel stay as vtium's goldens. The sections below say what each group of goldens shows and where it came from.

## The small displays

The goldens of the small displays (vtium/vtium#75): vtium's captures from `make tier3-minimal` at 5d3bbb6. The operator reviewed and accepted them on 2026-10-28, and accepted in advance the same day the goldens vtium/vtium#119 moves or adds within its bounds, so they judge; a golden of vtium's that nobody has reviewed yet goes in `../provisional.tsv` first. Each variant draws `SMALL_SCREENS` with a test font from `tools/testfont` and a shell prompt and steady cursor after the screen; `vt-restore` is compared with `cjk.png`. The fonts hold no CJK, so every CJK character is drawn as `?` across its two cells, vtium's missing glyph in a font that lacks U+25A1. When vtium loads fonts as vitrified sets with fallbacks (vtium/vtium#126), those cells change to the fallback's glyphs and these goldens move in their own commit.

| Golden | What it shows |
|---|---|
| `2d-320x240-psf8/small-console.png` | 320x240, 8x8 cells, 40 by 30. The ruler ending `40` in the last column; `bin` and `etc` bold blue, `run.sh` bold green, `notes.txt`, `lib.so` bold cyan; the eight background colors and the eight bright ones, four cells each; the six color names in their colors; `bold`, `faint` in grey, `under` underlined, `reverse` reversed and `struck` struck; a three-column box of sprite lines around `cpu`, `mem`, `load` and `12%`, `48M`, `0.08`; Latin-1; `double`, `curly`, `dotted` and `dashed` under their lines in each cell's bottom row, the double and curl drawn as the single line (vtium/vtium#119) and each dash from its cell's left edge for five of its eight pixels; a bar of 16 green full blocks and 16 light shades, then `50%`. |
| `2d-320x240-psf8/sgr.png` | The `sgr` screen wrapped at 40 columns: the `fgNN` and `bgNN` labels in their colors over three rows each, the styled words over two, the 256-color cube as six bands of two rows, and the 24-bit ramp over two rows. |
| `2d-320x240-psf8/boxdraw.png` | The `boxdraw` screen: a light box with a divider around its two text rows, a double box of two cells, a rounded box, shades, quadrants and eighths, all sprites at 8x8. |
| `2d-320x240-psf8/underline-styles.png` | The `underline-styles` screen wrapped at 40 columns: each style's label and its underlined text, the lower rows wrapping, the colored, bold, reversed and blue-background lines, and `?` for each wide character. The double and curly lines draw as the single line in each cell's bottom row (vtium/vtium#119), and each dash runs from its cell's left edge for five of its eight pixels. |
| `2d-320x240-psf8/underline-colour.png` | The `underline-colour` screen wrapped at 40 columns: each row's white text over a line in its SGR 58 color, red, sky blue or yellow, the curly ones drawn as the single line; green text over a magenta line; a green line that turns red after SGR 59; and no line for 58 alone. (vtium/vtium#119) |
| `2d-320x240-psf8/strike.png` | The `strike` screen wrapped at 40 columns: a line through the middle of each struck run, in white, red and bold, over an underline and a red line, in reverse, across the `?` of the wide characters, and stopping at SGR 29. (vtium/vtium#119) |
| `2d-320x240-psf8/wide-margin.png` | The `wide-margin` screen at its real edge, column 40: rulers ending in the last column; case 1's `?` in the last two columns; cases 2, 3 and 5 wrapped whole to the next row; case 4's dashes ending one column short of the edge, its `?` in the last two. |
| `2d-320x240-psf8/cjk.png` | The `cjk` screen: `Latin then CJK:` and `end` with four `?` between them, the Japanese and Korean rows as `?`, and the bars of the last two rows aligned. |
| `2d-640x480-psf16/small-console.png` | 640x480, 8x16 cells, 80 by 30: the `small-console` screen in the left half, its ruler ending at column 40, the decorations below their letters. |
| `2d-640x480-psf16/sgr.png` | The `sgr` screen at 80 columns: the labels over two rows each, the cube as six whole rows, and the ramp on one. |
| `2d-640x480-psf16/boxdraw.png` | The `boxdraw` screen at 8x16. |
| `2d-640x480-psf16/underline-styles.png` | The `underline-styles` screen at 80 columns, every line on its own row. |
| `2d-640x480-psf16/underline-colour.png` | The `underline-colour` screen at 80 columns, every line on its own row, the curly lines as waves in their colors. (vtium/vtium#119) |
| `2d-640x480-psf16/strike.png` | The `strike` screen at 80 columns, every line on its own row. (vtium/vtium#119) |
| `2d-640x480-psf16/wide-margin.png` | The `wide-margin` screen at column 80, its cases as at 320x240. |
| `2d-640x480-psf16/cjk.png` | The `cjk` screen at 8x16. |

The goldens of the guest without systemd (vtium/vtium#104, `../README.md`, The guest without systemd) are vtium's captures from `make tier3-nosystemd` on the branch that added it, each pixel for pixel the reviewed `2d-640x480-psf16` golden of the same screen, as the same display, configuration and font draw it under either init. The maintainer reviewed and accepted them on 2026-11-05, so they judge.

| Golden | What it shows |
|---|---|
| `sysvinit-640x480/sgr.png` | The `sgr` screen at 80 columns, drawn by the console the inittab started on tty2, with the udev daemon running. |
| `sysvinit-640x480/cjk.png` | The `cjk` screen at 8x16, the same console. |
| `sysvinit-no-udev/sgr.png` | The `sgr` screen, with no udev daemon: the card and the keyboard found in sysfs alone. |
| `sysvinit-no-udev/cjk.png` | The `cjk` screen, with no udev daemon. |
| `sysvinit-two-vts/cjk.png` | The `cjk` screen, drawn by tty2's console with a second console started on tty3 at the boot (vtium/vtium#139). |

The goldens of the frit variants (vtium/vtium#145, `../README.md`, Variants) are vtium's captures from `make tier3-minimal`: 640x480, the font the frit `dejavu-mono` generated at run time by the helper (ADR-1301 D2). The frit states no cell, so `2d-640x480-frit` draws in DejaVu Sans Mono's own cell, 9x16, 71 by 30 (ADR-1200 D17), recaptured at e8560705; `2d-640x480-frit-held`, whose helper never answers, draws in the built-in font's 8x16 cell, 80 by 30, as captured on the branch that added them. The maintainer reviewed and accepted them on 2026-11-05, so they judge, but for the three that card 5b of ADR-1204 D14 moved (Moved with vtium built-in, below).

| Golden | What it shows |
|---|---|
| `2d-640x480-frit/small-console.png` | The `small-console` screen once the helper's glyphs have arrived: its letters, digits and Latin-1 in DejaVu Sans Mono, antialiased, in 9x16 cells, so its 40-column ruler ends at x 360; the box lines, blocks and shades as the sprites. The ring of Å draws whole, its top row in the row above Å's cell (ADR-1306). |
| `2d-640x480-frit/cjk.png` | The `cjk` screen in the same frit and cell: `Latin then CJK:`, `end`, `ASCII` and the bars in DejaVu Sans Mono, and the Chinese, Japanese and Korean characters, which the font lacks, in GNU Unifont from the layer `unifont` that the frit names, set on DejaVu Sans Mono's baseline in their two 9-pixel cells (vtium/vtium#141, ADR-1204 D5). |
| `2d-640x480-frit-held/small-console.png` | The `small-console` screen with a helper that never answers: the screen before the helper's first answer, all in vtium built-in's 8x16 strike, cut from Terminus, in 8x16 cells. |
| `2d-640x480-frit-held/cjk.png` | The `cjk` screen with a helper that never answers, all in vtium built-in's 8x16 strike: the Latin text and the bars in its glyphs, and each Chinese, Japanese and Korean character, which it lacks, as its hollow box two cells wide. |

The goldens of the device variants (`../README.md`, Outputs and keyboards) are vtium's captures from `make tier3 VARIANTS="two-outputs-mirror two-cards-mirror usb-keyboards"` at 7da1d7a: 640x480, 8x16 cells, 80 by 30, in the 8x16 test font with unifont after it. Each is pixel for pixel the `2d-640x480-psf16` golden of the same screen, as vtium draws one grid on every output today. The maintainer reviewed and accepted them on 2026-11-05, so they judge. `two-cards-mirror`'s goldens also judge `two-cards-mirror-hotplug`. That variant's second card is a `bochs-display`, because QEMU refuses to hot-unplug a virtio-gpu card (`../README.md`, Outputs and keyboards).

| Golden | What it shows |
|---|---|
| `two-outputs-mirror/sgr.png`, `two-outputs-mirror/sgr@1.png` | The `sgr` screen on the first and the second output of one card. |
| `two-outputs-mirror/cjk.png`, `two-outputs-mirror/cjk@1.png` | The `cjk` screen on each output; `vt-restore` and `vt-restore@1` are compared with them. |
| `two-cards-mirror/sgr.png`, `two-cards-mirror/sgr@card1.png` | The `sgr` screen on the first card and the second. |
| `two-cards-mirror/cjk.png`, `two-cards-mirror/cjk@card1.png` | The `cjk` screen on each card. |
| `usb-keyboards/cjk.png` | The `cjk` screen with a USB keyboard in the port the example rule names. |

## Recaptured with the sets (vtium/vtium#126)

vtium draws only vitrified sets, so the small displays draw sets the guest builds before the console starts: the 8x8 test font with the built-in Unscii-8 after it, and the 8x16 one with unifont after it (`../guest/frits`). The sprites win over a fill font's glyphs, so box drawing, blocks, shades and Braille draw as before. Eight goldens moved, where a character the test font lacked, `?` before, now draws as Unscii-8's U+25A1, the missing glyph, at 8x8, since Unscii-8 holds none of them, and as unifont's glyph at 8x16. They were recaptured from `make tier3-minimal`, and the maintainer reviewed and accepted them on 2026-11-05, so they judge. The table's descriptions of those eight are the goldens before. The rows and columns that moved, counted from 1, with the pixels that differ:

- `2d-320x240-psf8/cjk`: 560 px; rows 1: cols 17-24; 2: cols 1-16,20-25; 3: cols 2-3,5-6,8-9,11-12,14-15
- `2d-320x240-psf8/strike`: 115 px; rows 9: cols 20-23,29-34
- `2d-320x240-psf8/underline-styles`: 140 px; rows 18: cols 16-19,25-30
- `2d-320x240-psf8/wide-margin`: 140 px; rows 3: cols 39-40; 6: cols 1-2; 8: cols 1-2; 10: cols 39-40; 13: cols 1-2
- `2d-640x480-psf16/cjk`: 1034 px; rows 1: cols 17-24; 2: cols 1-16,20-25; 3: cols 2-3,5-6,8-9,11-12,14-15
- `2d-640x480-psf16/strike`: 292 px; rows 7: cols 20-23,29-34
- `2d-640x480-psf16/underline-styles`: 305 px; rows 14: cols 16-19,25-30
- `2d-640x480-psf16/wide-margin`: 295 px; rows 2: cols 79-80; 4: cols 1-2; 6: cols 1-2; 7: cols 79-80; 10: cols 1-2

The goldens of the head-file variants (`../README.md`, Head files) are vtium's captures from `make tier3` with those variants at a717d83: 640x480, the console's first screen of each head file and the `cjk` screen of the two that give a login, in the 8x16 test font with unifont after it. The maintainer reviewed and accepted them on 2026-11-05, so they judge. Each first screen was the same, pixel for pixel, on three runs.

| Golden | What it shows |
|---|---|
| `heads-two-heads/cjk.png` | The `cjk` screen on the head desk, the first output; the second output is the head panel, with its own login prompt. Pixel for pixel `2d-640x480-psf16/cjk.png`. `vt-restore` is compared with it. |
| `heads-partly-open/partly-notice.png` | A red-bordered notice over the top two rows on a black screen: `config partly invalid, running what's valid`, then `Run vtium check-config /etc/vtium/vtium.conf to see why.` The notice covers the row of the login prompt. Recaptured from `make tier3` at 127b2ca3, where vtium reads its heads from vtium.conf. The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |
| `heads-partly-open/cjk.png` | The `cjk` screen, typed into the surviving head after the notice. Pixel for pixel `2d-640x480-psf16/cjk.png`. `vt-restore` is compared with it. |
| `heads-closed-broken/panic.png` | The panic screen of a console built without images, in a red-bordered box over the top 21 rows, as tall as the drawing. The maintainer's ASCII drawing of a panicked Tux at a computer, 32 columns by 20 rows, is on the left. To its right: `vtium.conf has errors and counts as closed: all input is off.`; that no display head can run because of the errors in `/etc/vtium/vtium.conf`, listed below; the errors of lines 13, 14 and 16, each wrapped at the box's edge: `consoles` cannot be "0", `isolated` cannot be "maybe", and the rule names head "kisok", which the file does not have; `More errors: 1`; and that this console takes no input, with the `vtium check-config /etc/vtium/vtium.conf` command for the full report. The rest of the screen is black, with no login prompt. Recaptured from `make tier3` on a minspec tree at b8d0e99e, when the panic screen gained the drawing (ADR-1401 D7). The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |
| `heads-closed-broken/panic+images.png` | The same panic screen in a console built with images, which draws the maintainer's 80x80 sprite of the panicked Tux in the drawing's place, at 3 times its size, the largest whole-number scale that fits the cells the ASCII drawing would take. The sprite, 15 rows tall at 3 times its size, is shorter than the text to its right, so the box ends below the text, over the top 18 rows. Captured from `make tier3 FEATURES=images` at b8d0e99e. The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |
| `heads-policy-typo/policy-panic.png` | The panic screen of a vtium.conf whose policy line reads `policy = opne` below `version = 2`, in a console built without images, in a red-bordered box over the top 21 rows, as tall as the drawing. The maintainer's ASCII drawing of a panicked Tux is on the left. To its right: `vtium.conf has errors and counts as closed: all input is off.`; that no display head can run because of the errors in `/etc/vtium/vtium.conf`, listed below; the error of line 18, that `policy` cannot be "opne", listed first, then the error of line 17, that vtium reads only `version = 1`, which comes before it in the file, each wrapped at the box's edge; and that this console takes no input, with the `vtium check-config` command for the full report. The rest of the screen is black, with no login prompt. Recaptured from `make tier3` on a minspec tree at b8d0e99e, when the panic screen gained the drawing (ADR-1401 D7). The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |
| `heads-policy-typo/policy-panic+images.png` | The same panic screen in a console built with images, which draws the maintainer's 80x80 sprite of the panicked Tux in the drawing's place. The sprite, 15 rows tall at 3 times its size, is shorter than the ASCII drawing, so the box ends below the text, over the top 16 rows. Captured from `make tier3 FEATURES=images` at b8d0e99e. The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |
| `heads-kiosk/cjk.png` | The `cjk` screen, typed through the USB keyboard that claims the closed kiosk's head, captured from `make tier3` at 043fcc7. Pixel for pixel `2d-640x480-psf16/cjk.png`. |

The goldens of the images variant (`../README.md`, Pictures) are vtium's captures from `make tier3-images` at 755b04a7, the commit before them: 640x480, 8x16 cells, 80 by 30, in the 8x16 test font with unifont after it, the console built with images. The pictures are `../t3_pictures.py`'s, and `PictureGoldenTest` in `../test_t3.py` finds each one in its golden, pixel for pixel, at the cell its screen places it. The maintainer reviewed and accepted them on 2026-11-05, so they judge.

| Golden | What it shows |
|---|---|
| `images-640x480/img-sixel.png` | A sixel picture of red, green, blue and yellow quarters in a white frame at row 3, column 5, 8 cells by 3 rows; an orange ring around a blue disc, 6 cells by 3, at column 44, over three rows of dots that show at its clear corners; and the line `After the first picture the cursor was at row 5, column 5.` |
| `images-640x480/img-kitty.png` | The quarters as a kitty picture at row 3, columns 5 and 30, with `<cursor` right of the second's bottom row; its yellow quarter alone, 4 cells wide and a row and a half tall, at row 8, column 5; and the whole picture scaled to 16 cells by 6 rows at row 8, column 30, its edges blended. |
| `images-640x480/img-relative.png` | An orange and violet parent at row 4, column 3, its cyan and magenta child at row 5, column 11, and the child's child at row 7, column 9; the second chain at row 12, column 49, row 13, column 57, and row 15, column 55, and nothing at row 4 on the right, where its parent was first placed. |
| `images-640x480/img-overwrite.png` | At row 3: the sixel at column 3 with its middle row gone under the `#` row and 4 cells of its bottom row erased; the kitty picture at column 23 whole over the `#` row; the kitty picture at column 43 with the `#` row drawn over it. |
| `images-640x480/img-delete.png` | The labels `kept`, `d=i`, `d=I` and `d=p` over row 3, the quarters only under `kept`; image 32 placed again at row 9, column 13; and, from row 13, the replies `i=33;ENOENT:Put command refers to non-existent image with id: 33 and number: 0`, which wraps onto row 14, and `i=32;OK` on row 15. Recaptured at b8d0e99e, when the replies followed kitty 0.50.0 (ADR-1100 D15). Provisional until the maintainer reviews it. |
| `images-640x480/img-scroll.png` | The yellow, green, blue and violet bands of the sixel at column 3 and of the kitty picture at column 20, on rows 1 to 4 beside `row 4` to `row 7`; the line that scrolled the screen on row 27; the prompt on row 30. `img-scrollforward` is compared with it. |
| `images-640x480/img-scrollback.png` | The scrollback after Shift+PageUp: the caption on row 1, both pictures whole on rows 2 to 7 from red to violet beside `row 2` to `row 7`. |
| `images-640x480/img-tmux-pane.png` | The page after tmux exits: `tmux played the test pattern in the top left of 4 panes, 2 by 2,` and `through mpv --vo=sixel, and returned to this page when it ended.`, then the prompt, with no colored pixel of the video left. Added with `img-tmux-pane` at ef3f7765, captured from that commit's run. |
| `images-640x480/img-animation.png` | Captured at 3d293dd5. At row 3, column 5, the quarters' third frame of four, where the animation stopped: cyan top left, green top right, blue bottom left, magenta bottom right, in the white frame; at row 3, column 20, the child's last frame, where it stopped after playing once: yellow top left and bottom right, magenta top right and bottom left; the two lines of text on rows 8 and 9, then the prompt. |
| `images-640x480/img-iterm2.png` | Captured at 3d293dd5. From row 3: the quarters from the PNG at column 3, 8 cells by 3; the GIF's last frame at column 15, yellow top left, blue top right, green bottom left, red bottom right; the PNG sent in parts at twice its size at column 27, 16 cells by 6; and the PNG at half its size at column 47, 4 cells by a row and a half. Rows 11 to 15 give the cursor's place after each, rows 5, 5, 8 and 4, at columns 3, 15, 27 and 47, then the prompt. |
| `images-640x480/img-placeholder.png` | Captured at 3d293dd5. The quarters at row 3, column 35, 8 cells by 3, drawn through placeholder cells, with nothing at column 5, where the cells were written before they moved; the child at row 9, column 5, 4 cells by 2, under the image id 16909060; a line of text under each, then the prompt. |
| `images-640x480/img-png.png` | At row 3: the quarters from a PNG sent inline at column 3, the ring and disc from a PNG file at column 23 with dots at its corners, the quarters from a temporary file at column 43, with `removed` under its reply, and from zlib-compressed pixels at column 63, each over its reply `i=41;OK` to `i=44;OK`; on row 10, `a file the user cannot read: i=45;EBADF:Failed to read image file`; and on row 11, `a file on rpc_pipefs the user can read: i=46;EBADF:Failed to read image file`, the prompt under it on row 12. `vt-restore` is compared with it. Recaptured at d35826d6, when img-png added row 11. |
| `images-login-640x480/login-image.png` | The login prompt of `images-login-640x480` (`../README.md`, Pictures), captured at 1ae5b4dd. The test disc picture is scaled, keeping its shape, until it covers the 640x480 display. It is centered and cut at the top and bottom, and the default background shows at the disc's transparent corners. The login prompt's text draws over it. The maintainer accepted it on 2026-11-15. |

## The minimal variants

`2d-potato-min` and `2d-potato-min-psf` draw every screen on the minspec machine, without images, `2d-potato-min` in the font set `terminus`, which vtium draws when no font is named, and `2d-potato-min-psf` in kbd's default 8x16 font (`../README.md`, Variants). Their goldens began as an earlier harness's captures of a minimal build with the same font backends vtium has. vtium draws most of them pixel for pixel, and those stay as vtium's goldens. The 27 that vtium drew differently, in 28 cases, hold vtium's capture since the work that made vtium's goldens the judge (ADR-1503): the ten screens of pictures, whose "no sixel" line quotes vtium's DA1 answer `?62;22c`; `underline-styles`, whose dashes run from each cell's left edge for five eighths of it; and in `2d-potato-min-psf`, `cjk`, `strike`, `wide-margin` and `emoji`, whose CJK characters and emoji draw in the built-in unifont, and `combining`, which draws each letter with its marks as one glyph. The same work recaptured `boxdraw` and `sixel-bound`, whose headings say vtium. `vt-restore` is compared with `cjk.png`. Six of `2d-potato-min-psf`'s goldens moved again with card 5b of ADR-1204 D14 (Moved with vtium built-in, below). Since 2026-11-18, `2d-potato-min` draws bitmap Terminus's 18-pixel strike in a 10x18 cell, with Unifont for the characters Terminus lacks, where it drew the compiled-in unifont at 8x16. Its 29 screens that moved hold vtium's captures from the wave 2 candidate, which the maintainer reviewed and approved on 2026-11-18.

## The minimal variants' sgr (vtium/vtium#152, vtium/vtium#273)

The `sgr` goldens of `2d-potato-min`, `2d-potato-min-psf` and `2d-640x480-psf16` are vtium's captures from `make tier3-minimal`. vtium shears a bitmap font's synthetic italic by 0.2 about its baseline, one pixel row at a time, so the word `italic` leans (ADR-1302 D4). The rows move right in bands of five. A font 16 pixels tall, as all three are, keeps the three rows above the baseline and every row below it still. In unifont, and in the 8x16 PSF test font made from unifont's glyphs, vtium shears about the strike's baseline, row 14: row 0 moves 3 pixels right, rows 1 to 5 move 2, rows 6 to 10 move 1, and rows 11 to 15 stay. In kbd's default8x16 it shears about the row under its `H`, row 12: rows 0 to 3 move 2 pixels right, rows 4 to 8 move 1, and rows 9 to 15 stay, so a letter's last three rows of ink stand together. The maintainer reviewed and approved the first two goldens on 2026-11-04, with the bands vtium drew then, which moved rows 0 and 1, 2 to 6 and 7 to 11 of unifont, and rows 0 to 4 and 5 to 9 of default8x16 with its row 15 1 pixel left. The three were recaptured at e87eba57 with the bands of 2026-11-07, and the maintainer reviewed and approved them on 2026-11-08. In each, only the six cells of `italic` moved: in pixel rows 6 and 11 of each cell in unifont and the test font, 26 pixels, and in pixel rows 4 and 9 in default8x16, 18 pixels. On 2026-11-18, `2d-potato-min`'s `sgr` golden moved with the rest of that variant to Terminus's 18-pixel strike, so the paragraph above holds for the other two.

## The default 2D variants (vtium/vtium#24, vtium/vtium#275)

The goldens of `2d-1280x800`, `2d-1366x768-potato`, `2d-7680x2160` and `2d-7680x2160-font32` are vtium's captures, drawn through vtium's own glyph engine and helper. `gl-1280x800` has no goldens of its own: `2d-1280x800`'s judge it, since vtium's GPU path draws the CPU path's bytes (ADR-1303 D1, D11; `../README.md`, Variants). The configurations name tier 3's text font set, the frit (a font set file) `tier3-text`: DejaVu Sans Mono with its Bold, Oblique and Bold Oblique faces, then Noto Sans CJK SC, then Noto Color Emoji (ADR-1503 D9). They state `display-dpi=86`, so DejaVu Sans Mono at 16 points draws in a 10x19 cell; at 32 points the cell is 20x38. `photo-scrollforward` is compared with `photo-scroll.png` and `vt-restore` with `cjk.png`.

Four choices of vtium show in these goldens:

- **Font set**: tier 3 tests whether vtium draws each script, so the frit `tier3-text` names one well-known open font for each. Bold and italic text draws in DejaVu Sans Mono's own Bold and Oblique faces, the Chinese, Japanese and Korean characters in Noto Sans CJK SC, and the emoji in Noto Color Emoji, at DejaVu Sans Mono's size (ADR-1200 D17). vtium searches no system fonts, so a character none of the three holds draws in the built-in unifont.
- **Cluster**: crates/vtium/README.md, "A cluster draws its own glyph, keyed by its whole text." In `combining`, `a` with U+0303 and U+0300 shows the grave above the tilde, reaching one pixel above its row, as ADR-1306 lets a mark do.
- **No eviction**: crates/vtium-render/README.md, "No scaled copy evicts a stored picture." In `sixel-evict-history`, picture 1 is still drawn in the scrollback.
- **W rule**: ADR-1200 D17. The cell is as wide as the wider of W's advance and W's ink at the cell's height: 10 pixels wide at a cell height of 19, 11 at 20, 20 at 38 and 20 at 39. In `sixel-evict-zoomed`, Ctrl+= zooms to an 11x20 cell, so the zoomed text and the picture's place move, and in the 32-point variant the grid is 20x38.

The maintainer accepted these screens' goldens in each of the four variants on 2026-11-05: `boxdraw`, `blocks`, `mosaic`, `sync-hold`, `sixel`, `sixel-ramps`, `sixel-bound`, `sixel-evict`, `sixel-evict-rotated`, `sixel-evict-history`, `sixel-evict-zoomed`, `photos`, `photo-scroll`, `photo-scrollback`, `mpv-sixel`, `tmux-2x2`, `tmux-3x3`, `kitty`, `kitty-photo`, `kitty-files`, `kitty-layers`, `s1-scroll` and `flood`.

## Re-baselined with the font set tier3-text (vtium/vtium#275)

Ten screens of each default 2D variant are vtium's captures from the full `make tier3 FEATURES='images bidi gpu'` run on the alpha.6 candidate at 0c1c8866, the first run that drew the frit `tier3-text`. The maintainer reviewed them as pictures on 2026-11-06 and accepted them. Seven of them replace goldens that the earlier harness drew with pango; `wide-margin`, `combining` and `cjk` replace vtium's earlier captures, which drew the CJK characters and the emoji in the built-in unifont. Against the goldens they replace, the letters' anti-aliasing differs everywhere, because vtium's glyph engine is not FreeType, and in `2d-7680x2160-font32` every column after the first moves, because pango drew those seven screens in a 19x38 cell. The table says what else each shows.

| Screen | What it shows |
|---|---|
| `sgr` | The 16 colors as `fgNN` and `bgNN` labels, `bold` in DejaVu Sans Mono Bold, `underline`, `reverse`, `bold-underline-red`, `faint` and `italic` in DejaVu Sans Mono Oblique; the 256-color cube and the 24-bit ramp; the prompt and cursor. |
| `colour-forms` | The 256-color and 24-bit forms of SGR 38 and 48, each a row of color swatches, and `bold green on blue` in the Bold face, twice. |
| `underline-styles` | Each underline style under its text, the curly, dotted and dashed lines in their own patterns, each dash running from its cell's left edge for five eighths of the cell; the red, bold, reversed and blue-background lines; row 14's `中文` and `日本語` in Noto Sans CJK SC under one curly line. |
| `underline-colour` | Each row's text over a line in its SGR 58 color; a green line that turns red after SGR 59; no line for 58 alone. |
| `strike` | A line through the middle of each struck run, in white, red and bold, over an underline and a red curly line, in reverse, across row 7's CJK characters in Noto Sans CJK SC, and stopping at SGR 29. |
| `wide-margin` | The rulers ending in the last column and each case's wide character at the left or the right margin, the CJK characters in Noto Sans CJK SC and the emoji in Noto Color Emoji. |
| `combining` | Each letter built from a base and marks beside its precomposed form, the two alike; the grave over the tilde of the seventh row reaches one pixel above its row. |
| `emoji` | Each emoji in Noto Color Emoji at DejaVu Sans Mono's size, inside its two cells: the face, the family, the Norwegian flag, the keycap 1, the thumbs up with a skin tone and the red heart; the text heart alone and with VS15, the same glyph in one cell; the emoji in a line of text, underlined and reversed. |
| `sixel-article` | The article's text with its bold, italic, faint, underlined, curly, dotted, dashed, struck, reversed, orange and truecolor words, the wide word `漢字` in Noto Sans CJK SC and the emoji in Noto Color Emoji; the sixel landscape and the sixel chart, which do not move. |
| `cjk` | `Latin then CJK:` with four Chinese characters, the Japanese and Korean rows in Noto Sans CJK SC, and the bars of the last row aligned. `vt-restore` is compared with it. |

## The screens' heading

The screens print `vtium tier 3` and no longer name another program: `boxdraw`'s box is headed `vtium tier 3`, and `sixel-bound`'s heading reads `One sixel with more work than vtium parses at once:`. No golden shows the old heading.

## A kernel message (card 1b)

| Golden | What it shows |
|---|---|
| `kmsg-notice/kernel-message.png` | 1366x768, the minimal configuration, once the kernel logged `tmpfs: Unknown parameter 'vtium_tier3_warning'` at level err while vtium showed its login prompt on tty2. The notice box spans the top of the boot display and holds that message, then the line `Press Esc to dismiss this message (15)`, the count at its first value, in black on pale red with a red border. It covers the row of the `tier3 login:` prompt, and the rest of the screen is black. The text is in vtium's built-in message font, recaptured at 53ab4528 for the release candidate of alpha.9; the maintainer accepted it on 2026-11-17. |

## The built-in font

The goldens of `builtin-font` (`../README.md`, The built-in font) are vtium's captures from `make tier3-minimal VARIANTS=builtin-font`, with the console built at bd05cf40, and `builtin-login.png` again from `make tier3-minimal` with card 5b of ADR-1204 D14. `builtin-login.png` is provisional (`../provisional.tsv`) until the maintainer reviews it. `builtin-notice.png` is not in that list, so it judges.

| Golden | What it shows |
|---|---|
| `builtin-font/builtin-login.png` | 1366×768, after the agent stopped vtium, removed `/etc/vtium`, the package's font folder, the font files tier 3 installs for vtium and the font helper, and started vtium again. `tier3 login:` in the top row, in white on black in vtium built-in's 8×16 strike, cut from Terminus, 3 pixels in from the left edge, and the block cursor after it; the rest of the screen is black. Its sidecar `builtin-login.tol` masks the cursor's cell, which blinks with no vtium.conf. |
| `builtin-font/builtin-notice.png` | The same screen once the kernel logged `tmpfs: Unknown parameter 'vtium_tier3_warning'` at level err. The notice box spans the top of the display and holds that message, then the line `Press Esc to dismiss this message (15)`, the count at its first value, in black on pale red with a red border. The box's text is vtium built-in's 8×16 strike, cut from Terminus, where `kmsg-notice/kernel-message.png` shows the same box in Unifont. The box covers the login prompt's row, and the rest of the screen is black. |

## Moved with vtium built-in (card 5b of ADR-1204 D14)

Card 5b of ADR-1204 D14 took the compiled-in GNU Unifont and Unscii-8 out of the console: vtium built-in is the one font compiled in, and GNU Unifont is the file every vtium build installs, which the layer `unifont` names (ADR-1204 D1, D5). The PSF variants' configurations name their frits in `../guest/frits` since then, where they named the PSF file. The 8x16 sets, `vtium-test-8x16` and `default8x16`, and the frit `dejavu-mono`, name the layer `unifont`. The 8x8 set `vtium-test-8x8` names none, since Unifont's glyphs do not fit an 8x8 cell, so vtium built-in's 8x8 strike draws what the 8x8 test font lacks. `2d-640x480-psf16` draws every golden as before, pixel for pixel. Fourteen goldens moved. They are vtium's captures from `make tier3-minimal` on the switch candidate with card 5b, at 005c86781, and `../provisional.tsv` lists each until the maintainer reviews it. The pixels that differ from the golden before:

- `builtin-font/builtin-login`: 251 px. The prompt in vtium built-in's 8×16 strike, where the compiled-in Unifont drew it.
- `2d-potato-min-psf/cjk` (1171 px), `emoji` (777 px), `wide-margin` (402 px), `underline-styles` (356 px), `strike` (286 px) and `combining` (151 px): the characters kbd's default 8x16 lacks draw in Unifont from the layer, on default8x16's baseline, 2 pixels higher than the compiled-in Unifont drew them. `vt-restore` is compared with `cjk`.
- `2d-320x240-psf8/cjk` (800 px), `wide-margin` (200 px), `underline-styles` (200 px) and `strike` (170 px): each character neither the 8x8 test font nor vtium built-in holds, the CJK characters among them, draws as vtium built-in's hollow box two cells wide, where the compiled-in Unscii-8 drew its U+25A1 in each cell.
- `2d-640x480-frit/cjk`: 1171 px. The CJK characters in Unifont from the layer, on DejaVu Sans Mono's baseline, 1 to 2 pixels from where the compiled-in Unifont drew them. The Latin text is as before.
- `2d-640x480-frit-held/small-console` (4364 px) and `cjk` (2609 px): before the helper's first answer the screen draws in vtium built-in's 8×16 strike, and the CJK characters as its hollow boxes, where the compiled-in Unifont drew both.


## A shader written for Ghostty (card G4 of #497)

The goldens of `gl-1280x800-ghostty` (`../README.md`, A shader written for Ghostty) are vtium's captures from `make tier3 VARIANTS=gl-1280x800-ghostty`, with the console built at 2e19875bf. Each is provisional (`../provisional.tsv`) until the maintainer reviews it.

| Golden | What it shows |
|---|---|
| `gl-1280x800-ghostty/sgr.png` | 1280x800 on the GPU path under virgl, the `sgr` screen under the vtlook `t3-ghostty-crt`: crt.glsl, Ghostty's CRT shader as its author wrote it, compiled on virgl's desktop OpenGL 4.3 context. The screen reads the right way up, from the top left. Each scanline is 3 pixels high, so the text blurs into blocks, and the colors keep their places. |
| `gl-1280x800-ghostty/cjk.png` | The `cjk` screen under the same shader, white text blurred into blocks on black. `vt-restore` compares with it, and the run's restored screen matched it byte for byte. |

## The frame clock (card T3)

The golden of `gl-1280x800-clock` (`../README.md`, The frame clock) is vtium's capture from `make tier3 VARIANTS="gl-1280x800-clock gl-1280x800-clock-1cpu"`, with the console built at 62000090c. It is provisional (`../provisional.tsv`) until the maintainer reviews it.

| Golden | What it shows |
|---|---|
| `gl-1280x800-clock/clock-off.png` | 1280x800 on the GPU path under virgl, after `t3 clock`, with the vtlook `t3-roll-afterglow` and `look-clock = off`. The top rows hold the 16 palette colors as text and as backgrounds, then a gray ramp across the full width. Below them are the line `the frame clock on an idle screen` and the prompt `$ ` with its block cursor, in DejaVu Sans Mono's 10x19 cell. roll's bar at time 0 lies on the top edge. It lifts the black background by 15 levels in the top row, fading to none about 40 rows down. The bar wraps, so it lifts the bottom rows the same way. `afterglow` reads the frame it draws, so nothing trails or fades. |

## The Symbols for Legacy Computing (vtium/vtium#521)

The goldens of `legacy-computing` (`../README.md`, Legacy computing) are vtium's captures from `make tier3 VARIANTS=legacy-computing`, with the console built at bd8a05269. Each is provisional (`../provisional.tsv`) until the maintainer reviews it.

| Golden | What it shows |
|---|---|
| `legacy-computing/legacy-chart.png` | 1366x768 on the CPU path, the look default with no font named in Cullet Mono's 11x24 cell, 124 by 32 cells. Every character of the Symbols for Legacy Computing and its Supplement that Unicode 18.0 assigns, 64 to a labelled row: vtium's sprites fill their cells for the 458 sextants, octants and block shapes, and Unifont draws the other 487 as 8x16 glyphs, 1 pixel from the cell's left and 5 from its top. U+1FB93 shows Unifont's wide glyph for it squeezed into one cell, and U+10FFFD vtium's missing glyph, a hollow box. |
| `legacy-computing/legacy-rectangle.png` | The same console: a rectangle with five holes in quadrants and in sextants, solid and joined; the same shape in the Supplement's separated quadrants and sextants from Unifont, whose pieces leave a wider gap between cells than inside them; a box drawing grid, a frame of one eighth blocks and three diamonds of light diagonals, each joined; and from Unifont the corners U+1CE16 to U+1CE19 with light verticals, the double diagonals and the ring of twelfth circles, whose pieces do not meet across cells. |
