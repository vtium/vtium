# VTium specimens

vtium's test card, drawn by vtium's renderer in memory for each display profile, from a 1-bit 320×240 panel up to a 2560×1440 monitor. See [the specimens issue](https://github.com/vtium/vtium/issues/142). Each profile's directory holds the screens and their collage, the font and configuration vtium uses there and why, and its vtium.conf.

A profile whose vtium.conf names no font shows what vtium draws on that display on a default install, with nothing configured. A default install has the fonts vtium's package installs: Cullet Mono, Terminus and GNU Unifont. With no font named, vtium draws its built-in look `default`, whose fonts are Cullet Mono, then Terminus, then its built-in font. vtium draws the first of them whose cell meets the cell the look asks of it, so Terminus draws at 16 pixels and Cullet Mono from 18. See [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). On a display too small for 80×25 cells of 16 pixels, vtium draws its built-in font's 8×8 strike instead. The profiles `1920x1080`, `2560x1440` and `320x240-tiny5` name a font set in their vtium.conf, and show that set.

| Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |
|---|---|---|---|---|---|---|---|
| [320x240-1bit](320x240-1bit/) | 1-bit | 8×8 | 40×30 | `vtium-builtin` | 24 | unapproved | [<img src="320x240-1bit/collage.png" width="160">](320x240-1bit/collage.png) |
| [320x240](320x240/) | 24-bit color | 8×8 | 40×30 | `vtium-builtin` | 24 | unapproved | [<img src="320x240/collage.png" width="160">](320x240/collage.png) |
| [320x240-tiny5](320x240-tiny5/) | 24-bit color | 6×9 | 53×26 | `tiny5` | 25 | unapproved | [<img src="320x240-tiny5/collage.png" width="160">](320x240-tiny5/collage.png) |
| [480x320](480x320/) | 24-bit color | 8×8 | 60×40 | `vtium-builtin` | 21 | unapproved | [<img src="480x320/collage.png" width="160">](480x320/collage.png) |
| [640x480](640x480/) | 24-bit color | 8×16 | 80×30 | `terminus` | 19 | unapproved | [<img src="640x480/collage.png" width="160">](640x480/collage.png) |
| [800x480](800x480/) | 24-bit color | 8×16 | 100×30 | `terminus` | 19 | unapproved | [<img src="800x480/collage.png" width="160">](800x480/collage.png) |
| [1366x768](1366x768/) | 24-bit color | 8×19 | 170×40 | `cullet-mono` | 16 | unapproved | [<img src="1366x768/collage.png" width="160">](1366x768/collage.png) |
| [1920x1080](1920x1080/) | 24-bit color | 11×24 | 174×45 | `jetbrains-mono` | 16 | unapproved | [<img src="1920x1080/collage.png" width="160">](1920x1080/collage.png) |
| [2560x1440](2560x1440/) | 24-bit color | 14×32 | 182×45 | `jetbrains-mono` | 16 | unapproved | [<img src="2560x1440/collage.png" width="160">](2560x1440/collage.png) |

`320x240-tiny5` shows an example font set, `tiny5`, the smallest font. vtium does not use it by default. vtium's own choice at 320×240 is the profile `320x240`.

An unapproved profile waits on the operator's review, and `unapproved.tsv` lists it: a drawing that moves it is reported as drift and fails nothing. An accepted profile fails on a moved pixel.

## Gray panels, simulated

vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). These renders take vtium's color drawing through that conversion, as Linux v7.3's drivers make it, to show what such a panel shows. They are simulations, not vtium's output, and judge nothing of vtium's drawing; a stale one is reported as its own kind of fault.

| Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |
|---|---|---|---|---|---|---|---|
| [320x240-gray4](simulated/320x240-gray4/) | gray4, simulated | 8×8 | 40×30 | `vtium-builtin` | 24 | simulation, unapproved | [<img src="simulated/320x240-gray4/collage.png" width="160">](simulated/320x240-gray4/collage.png) |
| [320x240-gray16](simulated/320x240-gray16/) | gray16, simulated | 8×8 | 40×30 | `vtium-builtin` | 24 | simulation, unapproved | [<img src="simulated/320x240-gray16/collage.png" width="160">](simulated/320x240-gray16/collage.png) |
| [640x480-gray16](simulated/640x480-gray16/) | gray16, simulated | 8×16 | 80×30 | `terminus` | 19 | simulation, unapproved | [<img src="simulated/640x480-gray16/collage.png" width="160">](simulated/640x480-gray16/collage.png) |

## The card

The card lays out the test cases of vtium's test repository, `tools/testcases`. A test case is at most 40 columns wide and 25 rows tall: its title in yellow on a row of its own, then its fixture, the bytes it writes to the terminal, with the words that explain it in gray. A page holds as many columns of test cases side by side as its grid fits, centered, and each column holds the test cases that fit its height, so a test case is never split. The first page starts with the title card. An isolated test case, one that changes a whole row or the whole screen, animates, or judges the grid's right edge, takes a page of its own after the others. A test case that runs only in the font sets it names is not on the card: the VT review asks it in each of them. The test cases, in order:

1. ASCII (`text/ascii`)
2. Latin-1 and Latin Extended (`text/latin`)
3. Greek and Cyrillic (`text/greek-cyrillic`)
4. Combining marks beside precomposed (`text/combining`)
5. CJK and Hangul, two cells each (`text/cjk`)
6. Punctuation and symbols (`text/symbols`)
7. Each attribute, then two together (`attributes/each`)
8. Resets, SGR 22 to 29, one a word (`attributes/resets`)
9. Underline styles, SGR 4:n (`attributes/underline-styles`)
10. Underline colors, SGR 58 (`attributes/underline-colors`)
11. Underline, strike and colors together (`attributes/together`)
12. Strike, SGR 9, ended by 29 (`attributes/strike`)
13. Conceal, SGR 8, ended by 28 (`attributes/conceal`)
14. 16 colors: SGR 30-37 and 90-97, bold (`color/sixteen`)
15. Backgrounds: SGR 40-47 and 100-107 (`color/backgrounds`)
16. 256 colors: the cube, the 16, the grays (`color/256`)
17. 24-bit color: SGR 38;2 and 48;2 (`color/24-bit`)
18. Reverse, dim, and SGR 39 and 49 (`color/reverse-dim`)
19. Colon and semicolon forms, SGR 38 48 (`color/forms`)
20. Grays: 232-255, then 24-bit steps (`color/grays`)
21. Box drawing (`sprites/boxes`)
22. Blocks, eighths, quadrants and shades (`sprites/blocks`)
23. Braille (`sprites/braille`)
24. Symbols for Legacy Computing (`sprites/legacy`)
25. Overline, SGR 53, ended by 55 (`escapes/overline`)
26. DEC special graphics, and REP (`escapes/charsets`)
27. DECCRA, DECFRA and DECERA (`escapes/rectangles`)
28. Emoji: skin tones, ZWJ, flags, keycaps (`emoji/emoji`)
29. UTF-8: bytes, script; font shaping (`emoji/utf-8`)
30. kitty below backgrounds and below text (`pictures/kitty-below`)
31. kitty above text; a=p moves the cursor (`pictures/kitty-above`)
32. kitty z-index and a deleted placement (`pictures/kitty-layers`)
33. kitty Unicode placeholders (`pictures/kitty-placeholders`)
34. kitty relative placements (`pictures/kitty-relative`)
35. Wide characters at the right edge (`emoji/wide-margin`)
36. A wide character put in the last column (`screen/wide-margin`)
37. Ink's colors, set with OSC 4, 10 and 11 (`screen/ink-scheme`)
38. DECDWL, DECDHL and DECSWL: ESC # 3 to 6 (`screen/double-size`)
39. DECSTBM: a region of six rows (`screen/scroll-region`)
40. Bidirectional text, and mode 2501 (`screen/bidi`)
41. DECSCNM: CSI ? 5 h (`screen/reverse-screen`)
42. OSC 4 after the text is written (`screen/palette-change`)
43. Blink, SGR 5, ended by 25 (`attributes/blink`)
44. Rapid blink, SGR 6, beside SGR 5 (`attributes/rapid-blink`)
45. DECSCUSR 4, a steady underline cursor (`screen/cursor-shape`)
46. kitty animation: a loop and two plays (`pictures/kitty-animation`)
47. kitty palette pictures, replies and ids (`pictures/kitty-spec`)

`tools/specimens/README.md` lists what the card leaves out and why.

## The message bars

After the card, each profile draws vtium's message bars: its notices and its on-screen display. The console's own overlay code draws them, on one screen, or on two on the 320×240 displays, where the four notices fill a screen of their own. See [the on-screen display issue](https://github.com/vtium/vtium/issues/169) and [the heads tracker](https://github.com/vtium/vtium/issues/156). A display shows one box, across its top, so the screens stack four bands, each the top of a drawing of its own with a line beneath the bar saying what it is: four notices at once, the most a head shows; the on-screen display's full line sharing the box with a notice; the full line alone; and the minimal dot in the top-right cell.

## Drawing and judging

`make specimens` draws every file here from the profile table. `make specimens-check` draws them again and compares them with what is committed: an image by its pixels, a text by its bytes, and a file here that the table does not draw. A difference in an accepted profile fails; one in an unapproved profile is drift, reported and not failed; a stale simulation is reported as its own kind of fault. These profiles draw from fonts that `make specimens-fonts` fetches: `320x240-tiny5`, `640x480-gray16`, `640x480`, `800x480`, `1366x768`, `1920x1080` and `2560x1440`. `make specimens-check` runs `make specimens-fonts` first, so it judges every profile. It is a gate of `make gates`, and CI's specimens job runs it too. `cargo test` runs the same check through `tools/specimens/tests/` but fetches no fonts: it judges every other profile and the text of all of them, and skips the images of those, naming `make specimens-check` as their judge. When `make specimens-check` cannot draw a profile because a pinned font is missing, it skips an unapproved one with why and fails an accepted one. A branch that moves specimens regenerates them in their own commit, listing what moved; `unapproved.tsv` is the only file here written by hand, and a conflict in the rest resolves by `make specimens-fonts && make specimens`.
