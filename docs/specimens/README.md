# VTium specimens

vtium's test card, drawn by vtium's renderer in memory for each display profile, from a 1-bit 320×240 panel up to a 2560×1440 monitor. See [the specimens issue](https://github.com/vtium/vtium/issues/142). Each profile's directory holds the screens and their collage, the font and configuration vtium uses there and why, and its vtium.conf.

A profile whose vtium.conf names no font shows what vtium draws on that display on a default install, with nothing configured. A default install has the fonts vtium's package installs: Cullet Mono, Terminus and GNU Unifont. With no font named, vtium draws its built-in look `default`, whose fonts are Cullet Mono, then Terminus, then its built-in font. vtium draws the first of them whose cell meets the cell the look asks of it, so Terminus draws at 16 pixels and Cullet Mono from 18. See [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). On a display too small for 80×25 cells of 16 pixels, vtium draws its built-in font's 8×8 strike instead. The profiles `1920x1080`, `2560x1440` and `320x240-tiny5` name a font set in their vtium.conf, and show that set.

| Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |
|---|---|---|---|---|---|---|---|
| [320x240-1bit](320x240-1bit/) | 1-bit | 8×8 | 40×30 | `vtium-builtin` | 18 | provisional | [<img src="320x240-1bit/collage.png" width="160">](320x240-1bit/collage.png) |
| [320x240](320x240/) | 24-bit color | 8×8 | 40×30 | `vtium-builtin` | 18 | provisional | [<img src="320x240/collage.png" width="160">](320x240/collage.png) |
| [320x240-tiny5](320x240-tiny5/) | 24-bit color | 6×9 | 53×26 | `tiny5` | 22 | provisional | [<img src="320x240-tiny5/collage.png" width="160">](320x240-tiny5/collage.png) |
| [480x320](480x320/) | 24-bit color | 8×8 | 60×40 | `vtium-builtin` | 17 | provisional | [<img src="480x320/collage.png" width="160">](480x320/collage.png) |
| [640x480](640x480/) | 24-bit color | 8×16 | 80×30 | `terminus` | 13 | provisional | [<img src="640x480/collage.png" width="160">](640x480/collage.png) |
| [800x480](800x480/) | 24-bit color | 8×16 | 100×30 | `terminus` | 13 | provisional | [<img src="800x480/collage.png" width="160">](800x480/collage.png) |
| [1366x768](1366x768/) | 24-bit color | 8×19 | 170×40 | `cullet-mono` | 11 | provisional | [<img src="1366x768/collage.png" width="160">](1366x768/collage.png) |
| [1920x1080](1920x1080/) | 24-bit color | 11×24 | 174×45 | `jetbrains-mono` | 11 | provisional | [<img src="1920x1080/collage.png" width="160">](1920x1080/collage.png) |
| [2560x1440](2560x1440/) | 24-bit color | 14×32 | 182×45 | `jetbrains-mono` | 11 | provisional | [<img src="2560x1440/collage.png" width="160">](2560x1440/collage.png) |

`320x240-tiny5` shows an example font set, `tiny5`, the smallest font. vtium does not use it by default. vtium's own choice at 320×240 is the profile `320x240`.

A provisional profile waits on the operator's review, and `provisional.tsv` lists it: a drawing that moves it is reported as drift and fails nothing. An accepted profile fails on a moved pixel.

## Gray panels, simulated

vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). These renders take vtium's color drawing through that conversion, as Linux v7.3's drivers make it, to show what such a panel shows. They are simulations, not vtium's output, and judge nothing of vtium's drawing; a stale one is reported as its own kind of fault.

| Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |
|---|---|---|---|---|---|---|---|
| [320x240-gray4](simulated/320x240-gray4/) | gray4, simulated | 8×8 | 40×30 | `vtium-builtin` | 18 | simulation, provisional | [<img src="simulated/320x240-gray4/collage.png" width="160">](simulated/320x240-gray4/collage.png) |
| [320x240-gray16](simulated/320x240-gray16/) | gray16, simulated | 8×8 | 40×30 | `vtium-builtin` | 18 | simulation, provisional | [<img src="simulated/320x240-gray16/collage.png" width="160">](simulated/320x240-gray16/collage.png) |
| [640x480-gray16](simulated/640x480-gray16/) | gray16, simulated | 8×16 | 80×30 | `terminus` | 13 | simulation, provisional | [<img src="simulated/640x480-gray16/collage.png" width="160">](simulated/640x480-gray16/collage.png) |

## The card

The card is one byte stream of vtium's own, written by `tools/specimens`, in blocks of 40×30 cells. A block is one 320×240 screen at 8×8, and a page holds as many blocks as its grid fits, centered. Each block holds tests, and each test opens with its heading in yellow, with the words that explain it in gray. A grid shorter than a block, such as the 53×26 that 6×9 cells give at 320×240, shows each block over more than one screen. Each screen repeats the block's title and number, and holds the tests that fit, so a test is never split. The blocks and their tests:

1. Text
    - ASCII
    - Latin-1 and Latin Extended
    - Greek and Cyrillic
    - Combining marks beside precomposed
    - CJK and Hangul, two cells each
2. Text
    - Punctuation and symbols
3. Attributes
    - Each attribute, then two together
    - Resets, SGR 22 to 29, one a word
    - Underline styles, SGR 4:n
    - Underline colors, SGR 58
4. Attributes
    - Underline, strike and colors together
    - Strike, SGR 9, ended by 29
    - Conceal, SGR 8, ended by 28
5. Color
    - 16 colors: SGR 30-37 and 90-97, bold
    - Backgrounds: SGR 40-47 and 100-107
    - 256 colors: the cube, the 16, the grays
    - 24-bit color: SGR 38;2 and 48;2
    - Reverse, dim, and SGR 39 and 49
6. Color
    - Colon and semicolon forms, SGR 38 48
    - Grays: 232-255, then 24-bit steps
7. Sprites and symbols
    - Box drawing
    - Blocks, eighths, quadrants and shades
    - Braille
    - Symbols for Legacy Computing
    - Nerd Font private use
8. Overline, charsets and rectangles
    - Overline, SGR 53, ended by 55
    - DEC special graphics, and REP
    - DECCRA, DECFRA and DECERA
9. Emoji and scripts
    - Emoji: skin tones, ZWJ, flags, keycaps
    - UTF-8: bytes, script; font shaping
    - Wide characters at the right edge
10. Wide characters in the last column
    - A wide character put in the last column
11. Ink, the scheme for e-paper
    - Ink's colors, set with OSC 4, 10 and 11
12. Double-width and double-height lines
    - DECDWL, DECDHL and DECSWL: ESC # 3 to 6
13. Scroll region
    - DECSTBM: a region of six rows
14. Right-to-left text
    - Bidirectional text, and mode 2501
15. Reverse video for the screen
    - DECSCNM: CSI ? 5 h
16. Palette change
    - OSC 4 after the text is written

`tools/specimens/README.md` lists what the card leaves out and why.

## The message bars

After the card, each profile draws vtium's message bars: its notices and its on-screen display. The console's own overlay code draws them, on one screen, or on two on the 320×240 displays, where the four notices fill a screen of their own. See [the on-screen display issue](https://github.com/vtium/vtium/issues/169) and [the heads tracker](https://github.com/vtium/vtium/issues/156). A display shows one box, across its top, so the screens stack four bands, each the top of a drawing of its own with a line beneath the bar saying what it is: four notices at once, the most a head shows; the on-screen display's full line sharing the box with a notice; the full line alone; and the minimal dot in the top-right cell.

## Drawing and judging

`make specimens` draws every file here from the profile table. `make specimens-check` draws them again and compares them with what is committed: an image by its pixels, a text by its bytes, and a file here that the table does not draw. A difference in an accepted profile fails; one in a provisional profile is drift, reported and not failed; a stale simulation is reported as its own kind of fault. These profiles draw from fonts that `make specimens-fonts` fetches: `320x240-tiny5`, `640x480-gray16`, `640x480`, `800x480`, `1366x768`, `1920x1080` and `2560x1440`. CI's specimens job runs `make specimens-fonts` and then `make specimens-check`, so it judges every profile. `cargo test` runs the same check through `tools/specimens/tests/` but fetches no fonts: it judges every other profile and the text of all of them, and skips the images of those, naming CI's specimens job as their judge. When `make specimens-check` cannot draw a profile because a pinned font is missing, it skips a provisional one with why and fails an accepted one. A branch that moves specimens regenerates them in their own commit, listing what moved; `provisional.tsv` is the only file here written by hand, and a conflict in the rest resolves by `make specimens-fonts && make specimens`.
