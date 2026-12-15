# tier2

Tier 2 for vtium: the renderer draws known screens into memory, and each is compared pixel for pixel with its baseline (vtium/vtium#17). The bytes go through `vtium-term` and the frames through `vtium-render`, into a double-buffered display in memory. The baselines are the judge: a difference from a baseline past its sidecar's tolerance fails the case.

The crate is a workspace member, so `cargo test --workspace` builds the tool and runs its self-tests. Every file the run reads is in this tree, and the baselines are in `baselines/`. The run stays out of the default test run, in a Makefile target that CI's `tier2` job runs on every pull request and whose report and images it keeps:

```
make tier2                       # every screen against its baseline, after make tier2-fonts
T2_WIRE=1 make tier2             # the same, each frame drawn from the screen file the session process writes
make tier2-fonts                 # fetch the outline fonts into their cache
make tier2-record                # draw each test case's missing baseline, unapproved (REASON=TEXT)
target/release/tier2 render      # draw every screen into out/render, those only the GPU path draws on llvmpipe, judging nothing
target/release/tier2 record --reason TEXT    # what make tier2-record runs
target/release/tier2 compare BASELINE ACTUAL [--tol FILE] [--diff OUT.ppm]
target/release/tier2 fetch-fonts # what make tier2-fonts runs
target/release/tier2 ghostty FILE.glsl... [--out DIR]   # draw shaders written for Ghostty over the shader card, printing each one's translation report
```

`run` takes `--out DIR` (default `out/` here, which git ignores). It writes each drawn screen to `out/actual/`, each difference to `out/diff/`, and the report to `out/report.json`, deleting any earlier report first. The report's `tools` names vtium's commit as `vtium`, `+dirty` with uncommitted changes, which `make tier2` passes in `T2_VTIUM_REV` as tier 3's report records it; a run started by hand records none. It exits 0 when every case passes, 1 when one does not, and 2 when it refuses to run. `compare` exits 0 on pass or near, 1 on fail and 2 on an input it refuses. Nothing here writes a baseline of a screen. `record` writes only a test case's baseline that is missing, and lists it as unapproved ([The test cases](#the-test-cases)).

| Path | What it is |
|---|---|
| `src/screens/` | The screens, with where each one's baseline lives. `mod.rs` holds `Case` and the list of every screen in the report's order, and each module beside it holds one kind of screen with its bytes and descriptions: `grid.rs` the block screens and the grid on its display, `text.rs` the text screens in unifont, `pointer.rs` the pointer and link screens, `small.rs` the small displays, `overlays.rs` the on-screen display, notices and panic screens, `images.rs` the picture screens, `isolated.rs` the small picture screens that each show one interaction, `outline.rs` the outline screens, `font_sets.rs` the screens of whole font sets, `lines.rs` the line size and sized run screens, `login.rs` the login picture screens, `looks.rs` the color filter, palette and shader screens, `clock.rs` the screens drawn on the frame clock, `slide.rs` the screens drawn while the grid slides, `ghostty.rs` the screens of shaders written for Ghostty, `ink.rs` the ink screens, and `bidi.rs` the right-to-left screens. `traces.rs` holds a row for each screen: the requirements it verifies and why it narrows its test configurations. |
| `src/draw.rs` | Drawing a screen: the terminal, the frames, the two buffers, and the configurations that must draw the same bytes. |
| `src/wire.rs` | The wire option: each frame through the session's encoder, the screen file and the compositor's mirror before it draws. |
| `src/fonts.rs` | The outline fonts the outline screens draw with, each pinned by its URL and SHA-256 and fetched into a cache, and the console's face over the glyphs vtium-config's engine generates from them. |
| `src/notices.rs` | The words of the overlay screens, each from the console function that gives it. |
| `src/inkfont.rs` | The ink test font, an outline font built in memory whose glyphs send their ink past their cells by known amounts, which the ink screens draw with. |
| `src/fitfont.rs` | The merged symbol test font, a short outline font of Powerline separators and icons built in memory, which the `glyph-fit` screens merge behind DejaVu Sans Mono. |
| `src/colorset.rs` | The vitrified set `emoji-rgba` draws with, built in memory. |
| `src/bands.rs` | The check that a screen drawn with line spacing holds in each row's text band the pixels it has with no spacing, at the rows the screen states the spacing adds. |
| `src/pointers.rs` | The pointer pictures of the pointer file screens, drawn from vtium's own `pointers.svg` and from Adwaita's `default` cursor file, which it pins by its URL and SHA-256 and fetches into a cache. |
| `src/pictures.rs` | The picture screens' kitty and sixel strings, generated from pixel rules, and what each screen feeds before each of its frames. |
| `src/ppm.rs` | Reading and writing binary PPM, refusing what it cannot judge. |
| `src/tol.rs` | Tolerance sidecars and their masks. |
| `src/compare.rs` | The comparison, its verdict, its regions and the diff image. |
| `src/report.rs` | The report's JSON. |
| `src/runner.rs` | The lists, their checks, and judging every case. |
| `src/trace.rs` | The check that each screen names the requirements it verifies and the reasons it narrows its test configurations, and why the GPU path does not draw a screen yet. |
| `src/gpu.rs` | The GPU path's screens: each drawn through `Renderer::draw_gpu` on a GL and judged against the CPU path's drawing within its own sidecar, a vtlook's spatial filters drawn through the chain of the packaged shader files, and the screens only the GPU path draws, each judged as its kind says. |
| `src/reference.rs` | Tier 2's own Rust versions of the formulas of sharpen, roll and afterglow, which their screens are judged against. |
| `src/clock.rs` | What the screens drawn on the frame clock draw and should show: the vtlook of each one's shader, built from the shader file's header, and each frame worked out by the shader's Rust version from the CPU path's drawing and the frame's tick. |
| `src/slide.rs` | What the screens drawn while the grid slides should show: each frame built by tier 2's model of the slide from the CPU path's drawings of the screen at rest. |
| `ghostty/` | Two shaders written for Ghostty's `custom-shader`, each its author's file byte for byte: `crt.glsl` (Unlicense) and `vhs.glsl` (MIT), from hackrdotsh/ghostty-shaders at 6b3e4d1c, each with its license in its own header. |
| `gpu/` | The GPU path's sidecars, `<screen>.tol`, one for each screen the GPU path draws and for each screen only the GPU path draws that is judged against a drawing: exact for now, `max_delta=0` and `max_pixels=0`, the maintainer's decision of 2026-11-03, and unapproved. |
| `src/testcases.rs` | The test repository's test cases: the test configurations read, each test case planned in each, drawn and judged against its baseline, and a missing baseline recorded. |
| `configurations.tsv` | Tier 2's test configurations, which every test case of the test repository runs in. |
| `src/bin/tier2.rs` | The commands. |
| `pending.tsv` | Each screen tier 2 owes and no screen draws yet, with the issue that owes it: a case the run reports as pending. |
| `unapproved.tsv` | vtium's baselines the operator has not reviewed. |
| `baselines/` | The baselines of tier 2's screens: see its README. |
| `tests/` | The self-tests: each malformed input refused, and each verdict of the run. |

## The screens

The baselines that were drawn first came from a renderer that used an outline font, DejaVu Sans Mono through FreeType, with Noto's CJK and color emoji fonts. Two of them judge vtium where no outline glyph shows: `blocks` and `blocks-spaced`, which hold only box-drawing and block sprites and spaces. They are drawn in a face that holds the space alone, in the cell DejaVu Sans Mono gave (9x16 at 16 pixels; 12x28 at 22 pixels with 6 rows of spacing), and a screen drawn that way is refused if any cell holds a character that is not a sprite or a space.

The outline screens draw text from a test font set (a frit, vtium's font set file) that names one open font for each script, in the frit's fallback order (ADR-1503 D9): DejaVu Sans Mono 2.37 with its Regular, Bold, Oblique and Bold Oblique faces, each named by `style=`, then Noto Sans Hebrew and Noto Sans Arabic from the Noto project's release of September 2024, then Noto Sans CJK SC 2.004, then Noto Color Emoji 2.051. DejaVu Sans Mono comes first, so its cell and its size are the font set's, and its `cover=` lines leave out the Hebrew and Arabic blocks, which the two Noto fonts' `cover=` lines take, so Hebrew and Arabic each draw from their own font (ADR-1004 D14). `src/fonts.rs` pins each font by its URL and SHA-256, and `make tier2-fonts` fetches them into `$XDG_CACHE_HOME/vtium/tier2/fonts` (or the directory `VTIUM_TIER2_FONTS` names) and checks each against its SHA-256; DejaVu Sans Mono's four faces come from its release archive, which is unpacked with `tar` and removed. No font is committed, and no font of the system's reaches tier 2. `make tier2` runs `make tier2-fonts` first, and an outline screen whose fonts are absent or not their pinned bytes is an `error` that names `make tier2-fonts`. CI's tier2 job caches the fonts under a key of `src/fonts.rs`.

An outline screen draws as the console draws a frit: through vtium's own face for a frit (`vtium::font::Chosen`), at 16 pixels, in the cell the frit's first source gives there, DejaVu Sans Mono's 9x16. Tier 2 reads what the screen shows in each style, bold, italic, both or neither, after its bytes and again after its second part, as the console reads its displays to ask the helper for glyphs; vtium-config's engine, the one the helper runs (ADR-1301 D2), generates those glyphs from the frit with the cache as its only font directory; and the console's store of generated glyphs holds them, as it holds the helper's answers. A character that no source of the frit holds draws in the built-in font, fitted to the cell, as the console draws it. The console also starts the helper's fill at each cell, and the fill's first answer brings the font's own underline and strike-through lines whatever the screen shows. Tier 2 holds that first answer where the screen shows nothing the helper draws, so a screen of underlined spaces takes the font's lines.

A screen tier 2 owes and cannot draw yet is listed in `pending.tsv` with what it waits for. A screen whose drawing shows a defect is drawn by `screens::WAITING`, which `tier2 render` draws and `tier2 run` does not, so no baseline records the defect, and it is listed in `pending.tsv` with the issue that owes the fix; when the fix lands, the screen moves to `screens::CASES`. A baseline that no screen draws is `missing`, and fails. A screen that takes up a pending row adds its baseline to `baselines/`, unapproved until the maintainer reviews it, and the row goes.

The outline screens, in the test font set at 16 pixels:

| Screen | What it covers |
|---|---|
| `ascii`, `palette`, `inverse`, `box`, `underline`, `strike`, `deco-config`, `deco-force`, `combining`, `mosaic`, `legacy`, `redraw` | The text screens their `-unifont` twins draw, in DejaVu Sans Mono's 9x16 cell, `mosaic` 72 by 16 cells, `legacy` 72 by 12 and the others 48 by 10: printable ASCII, the palette, reverse video, box drawing, each underline style, strike-through, the configured decoration colors with and without `force-decoration-colors`, combining marks shaped by the engine, the mosaic sprites, the block shapes of Symbols for Legacy Computing, and four frames into two buffers |
| `bold` | Bold, italic and bold italic beside regular, drawn from DejaVu Sans Mono's Bold, Oblique and Bold Oblique faces |
| `underline-spaces` | Each underline style, the strike and the overline over spaces alone, with no character the font draws on screen: the lines where DejaVu Sans Mono's own tables put them, as on the `underline` screen |
| `emoji-mono` | The emoji screen in the frit as a default install draws it without its color emoji font, which ends it with GNU Unifont, the layer `unifont` every build installs: each emoji in the text color, from DejaVu Sans Mono, Noto Sans CJK or Unifont |
| `cjk`, `wide-deco` | Chinese, Japanese and Korean from Noto Sans CJK behind DejaVu Sans Mono, each wide character across both of its cells: alone, between narrow letters, in bold and in reverse, and under each underline style and strike-through |
| `emoji`, `vs16` | Color emoji from Noto Color Emoji 2.051: the heart with VS16 drawn as the color emoji font's red heart across two cells, though DejaVu Sans Mono holds a text heart, which the hearts with VS15 and no selector draw |
| `osd` | The render timer's line, `Report::osd()`'s, in the on-screen display's line of the console's overlay, over text in the test font set: the console draws its notices and the on-screen display from the built-in font whatever the head's font set is (ADR-1401 D5) |
| `mosaic-spaced-12`, `mosaic-spaced-30`, `emoji-spaced-12`, `emoji-spaced-30` | Line spacing (ADR-1302 D13), each screen at two spacings set by the frit's `line-spacing=`. On the 16-pixel text, 12 per cent is 1.92 rows, which round to 2, split 1 above the text band and 1 below it, so the cell is 9x18; 30 per cent is 4.8 rows, which round to 5, split 3 above and 2 below with the odd row above, so the cell is 9x21. The `mosaic-spaced-` screens are the `mosaic` screen, its sprites stretched to the whole cell so they join from row to row. The `emoji-spaced-` screens are 48 by 10 cells: a box of light lines whose sides join from row to row, Latin letters that keep their size on their baseline, emoji that keep theirs, underlines and strikes that move down with the text band, a background that fills the added rows, and blocks and lines that fill the cell. Arabic is left out, since `fit=room` draws as `natural` until the right-to-left work builds it. Each screen states the rows its spacing adds, and each time it is drawn, tier 2 draws it again with no spacing and checks that every cell but a sprite's holds those pixels in its text band at the stated rows down (`src/bands.rs`); a drawing that does not is an error, so a spacing rounded or split otherwise fails the run |
| `img-bands`, `kitty-bands`, `img-sixel`, `sixel-vte`, `img-scale`, `img-region`, `img-rotated`, `img-moves`, `img-banner-bg`, `img-banner-text`, `img-ed2`, `kitty-text`, `kitty-banner-bg`, `kitty-banner-text` | Pictures over outline-font text, sent as kitty commands and sixel strings through the terminal's own handlers (ADR-1100): a half-transparent picture in each of kitty's three layers; sixels over text, cut by text written over them, one of them written by hand as a program sends it; pictures at their own size, fitted to a box of cells, and made in another cell size; a region scroll that moves, cuts and keeps pictures; pictures on a display turned right; and, over four frames, a picture moved, removed and added, a picture the size of the screen replaced on each frame under a scrolling banner in two layers, and ED 2. Each `img-` screen sends its images and puts them by commands of their own, and each `kitty-` twin sends and places each image with one command, so `kitty-bands` and the two `kitty-banner-` screens draw the same pixels as their `img-` twins |

The right-to-left screens judge how vtium draws Hebrew and Arabic (ADR-1004 D14). Tier 2 builds with the bidi feature, as the vtium package does, so its terminal reorders each paragraph, and its renderer and the console's face join Arabic letters. Each screen has a twin ending `-1bit`, drawn the same way on a 1-bit display:

| Screen | What it covers |
|---|---|
| `bidi-mixed` | Hebrew, Arabic, Latin, digits and brackets mixed in five left-to-right paragraphs, in the test font set: each right-to-left run reordered, digits left to right, brackets mirrored, Arabic joined and the lam-alef ligature across two cells (ADR-1004 D3, D6, D7) |
| `bidi-mixed-rtl` | The same rows as right-to-left paragraphs, set by SCP 2 (ADR-1004 D2, D5) |
| `bidi-title` | A right-to-left paragraph naming Article 1 of the Universal Declaration of Human Rights by its Arabic title, with UDHR and two numbers inside it: Noto Sans Arabic's lam-alef, drawn as two glyphs, as one ligature against the right edge of its two cells, and ain in its initial form joining the final lam-alef in al-i'lan (vtium/vtium#389) |
| `bidi-explicit` | Explicit mode, BDSM reset: two left-to-right and two right-to-left paragraphs a program laid out itself, drawn in the order written, brackets mirrored in the right-to-left ones (ADR-1004 D4) |
| `bidi-cursor-block`, `bidi-cursor-bar` | A block and a bar cursor on a right-to-left Arabic letter: the block covers the letter's cell, and the bar stands on the cell's right side (ADR-1004 D9) |
| `bidi-selection` | A selection dragged across a mixed row, which holds the cells between its ends in written order and so shows in pieces (ADR-1004 D10) |
| `bidi-unifont` | Arabic in the built-in GNU Unifont, drawn through the console's built-in face, each joined letter by its Arabic presentation form (ADR-1004 D6) |

The scripts screens draw text in a cell half an em wide, as the showcase draws it. They use a second font set, the scripts frit. `src/fonts.rs` pins its fonts, and `make tier2-fonts` fetches them with the others. The frit names Iosevka Term 34.9.1, which `fetch` unpacks from its release's zip archive with `unzip`. Then it names Noto Sans Devanagari, Noto Sans Bengali and Noto Sans Arabic from the Noto project's release of September 2024. These are the fonts the showcase's scripts scene draws those scripts with. Iosevka Term comes first, so its cell at 40 pixels, 16x40, is the frit's. Both baselines are unapproved until the maintainer reviews them at 1:1:

| Screen | What it covers |
|---|---|
| `scripts-indic` | The first sentence of the Universal Declaration of Human Rights in Hindi and in Bengali, 72 by 2 cells, wide enough for the Hindi line's 70 cells under ADR-1006's cluster widths: each Indic cluster and letter wider than its cell squeezed sideways to it at full height (ADR-1307 D1, vtium/vtium#261) |
| `scripts-arabic` | The Declaration's first sentence in Arabic and a line naming the Declaration by its Arabic title with UDHR and two numbers in it, both right-to-left paragraphs set by SCP 2, 64 by 2 cells: joined Arabic in a cell narrower than many of its letters, each letter no wider than its cell kept at its width with a tatweel toward the letter it joins (ADR-1302 D2, vtium/vtium#389) |

The proportional screen draws a proportional text font as a font set's only source. Its font set, the proportional frit, names Noto Sans CJK SC 2.004 alone, the test frit's pinned font for Chinese, Japanese and Korean. Its Latin letters and digits each advance by a width of their own, and it does not mark itself fixed-pitch. So the font helper takes its cell as wide as its digit zero (ADR-1311 D1): 6x16 at 16 pixels and 12x32 at 32. No font is added for it. The baseline is unapproved until the maintainer reviews it at 1:1:

| Screen | What it covers |
|---|---|
| `proportional` | W, i, m and the zero mixed in words and in runs, a sentence with digits, a bold row, and W, i, m and the zero on cells of their own backgrounds, 32 by 4 cells at 16 and 32 pixels: each letter at its own size, centred on its advance, i narrow in its cell, and W and m reaching past both edges into their neighbours and over their backgrounds, nothing squeezed (ADR-1311 D1, ADR-1302 D7) |

The `frit-` screens draw the font sets vtium ships for scripts that need room above and below their letters, and for Chinese, Japanese and Korean (vtium/vtium#204), read from `crates/vtium-config/frits/scripts/` as they ship. Each set names its fonts by family, and the engine finds each family among the cached fonts, its only font directory. `src/fonts.rs` pins the file of every family the sets name: Noto Sans Mono and each script's Noto font from the Noto project's release of September 2024, and the Japanese, Traditional Chinese and Korean faces of Noto Sans CJK 2.004, each a file of its own. A unit test holds the pins equal to the families the sets name. `make tier2-fonts` fetches them with the others. Each screen draws at 32 pixels of text, in Noto Sans Mono's 14x32 cell, made taller by the set's own `line-spacing=`. Each baseline is unapproved until the maintainer reviews it at 1:1:

| Screen | What it covers |
|---|---|
| `frit-arabic` | `arabic`, with 30 per cent of line spacing: Arabic with every vowel mark, Persian and Urdu, each mark inside its own row |
| `frit-hebrew` | `hebrew`, with 10 per cent: a verse with vowel points and cantillation marks, and a line with vowel points |
| `frit-indic` | `indic`, with 40 per cent: a line in each of its ten scripts, with vowel signs, reph and conjuncts. Each cluster draws at full height, squeezed sideways where it is wider than its cells (ADR-1307 D1) |
| `frit-kannada-syllables` | `indic`, with 40 per cent: Kannada conjuncts that Unicode's grapheme rules cut into several clusters, each syllable shaped once and drawn across its clusters' cells, and the same syllables drawn split where a change of color or style runs through them (ADR-1203) |
| `frit-thai-lao` | `thai-lao`, with 25 per cent: Thai and Lao with marks stacked above and below |
| `frit-vietnamese` | `vietnamese`, with 25 per cent: capitals whose two stacked marks fill the rows added above, under a row of descenders, and letters precomposed and decomposed drawn alike |
| `frit-cjk-jp` | `cjk-jp`, with no line spacing: ten Han characters whose forms differ by region in their Japanese forms, Japanese with kana and full-width punctuation, and Latin beside Han on one baseline |
| `frit-cjk-tc` | `cjk-tc`, with no line spacing: the same ten Han characters in Taiwan's forms, Traditional Chinese with bopomofo and centred full-width punctuation, and Latin beside Han |
| `frit-cjk-kr` | `cjk-kr`, with no line spacing: the same ten Han characters in their Korean forms, Korean in Hangul syllables and letters, and Latin beside Hangul and Han |

Each screen frames its lines in a box of light lines whose left side joins from row to row, through the added rows. The fourth CJK set, `cjk-sc`, has no screen of its own: the `cjk` and `wide-deco` screens draw Noto Sans CJK SC's Simplified Chinese forms.

The ink screens judge where glyph ink that passes its cell draws (ADR-1302, ADR-1306). Tier 2 reads no font of the system's, so each draws the ink test font that `src/inkfont.rs` builds in memory, written as vtium-config's tests write theirs, alone in a frit, through the console's face for a frit as the outline screens draw. Its glyphs pass their cells by known amounts, which its module lists: accents up to half a cell above the row, a cedilla and marks below it, hooks and an ideograph's bar a quarter of a cell past each side, and an Arabic mark past the one row that ink may reach. An ink screen is drawn once for each of its takes, each at a cell height of its own and with bytes of its own fed after the screen's, such as a cursor's shape and place, or in blinking text's hidden phase, and the drawings are stacked from the top in one image, each at the left and padded with grey on the right where it is narrower than the widest. Each ink screen has a twin ending `-1bit`, drawn the same way on a 1-bit display, and a twin ending `-dejavu`, with its own `-1bit` twin, that draws the same bytes and takes in the test font set without its color emoji font, DejaVu Sans Mono's four faces, Noto Sans Hebrew and Arabic and Noto Sans CJK, so the rules show on a real font's ink, which passes its cell less often and by less.

| Screen | What it covers |
|---|---|
| `overflow-accents` | Accented capitals at every cell height from 12 to 32 pixels under rows of `gjpqy___` on cells of two alternating colors, on the grid's first row, reversed, under a selection that covers the row above and one that does not, and blinking; then at 16 pixels a block, an underline and a bar cursor on an accented capital and on the cell above it, and the blinking letters in their hidden phase (ADR-1306 D1, D2, D4, D6) |
| `overflow-marks` | Arabic letters with marks above and below at every cell height from 12 to 32 pixels, lam with shadda and fatha at its full height, and a superscript alef past the reach, moved or scaled (ADR-1306 D1, D2) |
| `overflow-meet` | A descender in one row and an accent in the row below meeting in two colors, at 16 and 32 pixels (ADR-1306 D4) |
| `overflow-spaced` | The accents and marks with 30 per cent of line spacing, at 16 and 32 pixels (ADR-1306 D8) |
| `overflow-pictures` | Accents and marks reaching into the cells of kitty pictures below the backgrounds, below the text and above it, and of a sixel (ADR-1306 D7) |
| `overhang-italic` | The font slanted for italic over alternating cells, underlined, struck, selected, under a block cursor and beside it, right to left, and blinking, at 16 and 32 pixels (ADR-1302 D4, D7, D8) |
| `overhang-wm` | W and m, regular and bold, in a cell set by W's ink, beside ƒ, whose hooks reach both ways (ADR-1302 D1, D2) |
| `overhang-underscore` | The underscore and `gjpqy` at every cell height from 12 to 32 pixels, each whole in its own cell (ADR-1302 D3) |
| `overhang-wide` | A wide glyph whose bar reaches both neighbours, beside narrow text, at the grid's last two columns and wrapped from the last column (ADR-1302 D5) |

The glyph-fit screens judge how vtium fits the glyphs of a symbol font merged behind the main font to the cell. Each draws DejaVu Sans Mono with the merged symbol test font that `src/fitfont.rs` builds in memory, which `cover=` merges behind it for the Private Use Area. The screens are 24 by 5 cells, drawn at 16 and 32 pixels. The symbol font is short: its ascent and descent span 0.8 em, where DejaVu Sans Mono's span about 1.16 em. A separator that runs from the cell's top row to its bottom row shows that the font helper scales each merged symbol to the cell.

| Screen | What it covers |
|---|---|
| `glyph-fit` | A prompt of Powerline segments, a house icon and a folder icon, Latin letters with combining marks, and box drawing and blocks that vtium draws itself: each separator fills its cell's height, so the colored segments join it, each icon stands in the middle of its cell, and the box lines and blocks join from row to row (ADR-1302 D5) |
| `glyph-fit-spaced` | The same rows with 30 per cent of line spacing, beside two Legacy Computing bars that no font of the set holds, which the font set's `fit=` draws as `natural`: the separators, box lines and blocks stretch to the whole taller cell, the icons and letters keep their size on the baseline, and the two bars keep the text band's height, with a gap between the rows (ADR-1302 D13) |

vtium's own screens are drawn in unifont:

| Screen | What it covers |
|---|---|
| `edges`, `edges-right`, `edges-upside-down`, `edges-left` | A display 5 pixels wider and 3 taller than its whole cells, and a wide character whose second column the display lacks, in each orientation |
| `scroll-unifont`, `scroll-unifont-right` | A screen that moves three rows up and one down between two frames, on a display with a border around its grid, upright and turned right |
| `erase-pen` | Erases, an insert and a scroll under a pen of bold, underline, strike and a red background, which leave plain red cells |
| `vs16-unifont`, `vs16-wcwidth` | The `vs16` screen by the Unicode width method and by wcwidth |
| `wide-deco-unifont` | The `wide-deco` screen, its caption saying the last-column character wraps |
| `redraw-unifont` | Four frames into two buffers, which must end equal to each other and to a fresh draw |
| `pointer-default`, `pointer-text`, `pointer-pointer`, `pointer-crosshair`, `pointer-wait`, `pointer-progress`, `pointer-not-allowed`, `pointer-move`, `pointer-ew-resize`, `pointer-ns-resize` | Each pointer shape a program can set with OSC 22, drawn by the renderer over a dark row and a light row of text, as vtium draws the pointer into the frame on every display |
| `pointer-file-default`, `pointer-file-text`, `pointer-file-pointer`, `pointer-file-crosshair`, `pointer-file-wait`, `pointer-file-progress`, `pointer-file-not-allowed`, `pointer-file-move`, `pointer-file-ew-resize`, `pointer-file-ns-resize` | The same ten shapes drawn from vtium's own pointer file, `crates/vtium/install/pointers.svg`, as `pointer-theme` names it (ADR-1309): the font helper's SVG code draws each picture, and tier 2 checks it as the console checks the helper's answer before the renderer takes it |
| `pointer-file-adwaita` | The default shape from a cursor theme, Adwaita 51.0's `default` file at nominal size 24, read by the font helper's Xcursor code. `src/pointers.rs` pins the file by its URL and SHA-256, and `make tier2-fonts` fetches it into `$XDG_CACHE_HOME/vtium/tier2/pointers`. It is never committed |
| `pointer-file-turned` | The default shape from vtium's pointer file on a display turned right, where the picture turns with the screen |
| `pointer-change` | The wait shape, then the pointer shape set between frames: the hand alone, with nothing of the hourglass left, in both buffers and in a fresh draw |
| `small-320x240` | minspec's display floor, a 320x240 display in an 8x8 PSF2 font as 40 by 30 cells: a shell session with a line that wraps, sprites, colors, decorations plain and in color, characters the font lacks, and text in the last column and row (vtium/vtium#75, #119) |
| `small-640x480` | A 640x480 display in an 8x16 PSF1 font as 80 by 30 cells, where everything vtium supports is usable: the same parts at 80 columns, with more styles and color ramps (vtium/vtium#75, #119) |
| `look-amber`, `look-deuteranopia`, `look-amber-floor`, `look-green`, `look-white`, `look-deuteranopia-correct` | A vtlook's color filters on the CPU path, merged into one color table that every pixel is looked up in, the pointer's included: an amber tint with more contrast, a simulation of deuteranopia, the amber look with a brightness floor of 0.15 (ADR-1304 D21), the green and white presets (ADR-1304 D2), and the deuteranopia preset, which corrects for deuteranopia, read from its file in `crates/vtium/install/looks` by vtium-settings's vtlook reader |
| `look-cube-sepia` | A vtlook's cube filter on the CPU path: `cubes/sepia.cube`, a 3D color table of 9 a side that holds the sepia matrix, read by the console's `.cube` reader and sampled into the color table of 33 a side. The screen is `look-amber`'s, and every pixel turns a warm brown, a cream or black (ADR-1304 D2, D9) |
| `look-dim`, `look-high-contrast`, `look-night`, `look-protanopia`, `look-tritanopia` | The preset vtlooks of color filters vtium ships, read from their files in `crates/vtium/install/looks` by vtium-settings's vtlook reader, on `look-amber`'s screen: the dim screen, more contrast, the warm night light, and the corrections for protanopia and tritanopia (ADR-1304 D8, D21) |
| `shader-plain`, `shader-scanlines`, `shader-scanlines-dense`, `shader-mask`, `shader-mask-slot-right` | The shader card with no vtlook, then the scanlines and mask shaders, which draw on both paths, each at its defaults and at one other setting: scanlines every second row at 0.6, and the slot mask at 0.6 in stripes two pixels wide on a display turned a quarter right, where the mask follows the panel's own columns (ADR-1304 D3, D15). The screens only the GPU path draws are in [The shaders](#the-shaders) |
| `palette-kiln`, `palette-dracula`, `palette-catppuccin-latte`, `palette-catppuccin-frappe`, `palette-catppuccin-macchiato`, `palette-catppuccin-mocha`, `palette-tokyo-night`, `palette-tokyo-night-storm`, `palette-tokyo-night-moon`, `palette-tokyo-night-day`, `palette-gruvbox-dark`, `palette-gruvbox-light`, `palette-sunny`, `palette-ink` | Each color scheme vtium ships, read from its file in `crates/vtium/install/palettes` by vtium-settings's palette reader and given to the terminal as a head gives a look's palette (ADR-1205 D10). Each draws one screen of 40 by 12 cells: the sixteen colors as labelled swatches, normal, bold and dim text, colored words, a prompt, an `ls --color` listing, a `git diff`, the cursor, and a selected line, in the scheme's cursor and selection colors where its file sets them |
| `small-320x240-1bit`, `small-640x480-1bit`, `palette-unifont-1bit`, `underline-unifont-1bit`, `legacy-unifont-1bit` | The same screens on a 1-bit display, each cell lit or unlit by its colors and every pixel black or white (vtium/vtium#135) |
| `light-theme-1bit` | A light theme set by OSC 10 and 11 on a 1-bit display: the screen lit and the default text unlit, colored cells flipping from it (vtium/vtium#135) |
| `osd-full`, `osd-minimal` | vtium's on-screen display over a shell session in unifont: the full line in its status box across the top, and the minimal dot in the top-right cell, each drawn as the console draws it over a frame (ADR-1401 D5, vtium/vtium#169) |
| `notice-trial-800x480` | The countdown notice of a trial of a new configuration on the small display, over the same shell session as the notices below: every head shows it on every lit display while the trial's count runs, above anything else it shows, and its seconds count down (ADR-1401 D12). The words come from `notice::trial`, so a reworded notice moves the baseline |
| `notice-no-keyboard`, `notice-anti-lockout`, `notice-rescue`, `notice-rescue-no-head`, `notice-oneshot`, `notice-no-console-opened`, `notice-head-file`, `notice-head-file-two`, `osd-full`, `osd-full-other`, `osd-minimal`, `osd-minimal-other`, `osd-full-notice`, `osd-minimal-notice` and `notices-four`, each ending `-800x480` and `-3840x540` | Every message bar vtium draws, over a shell session, at two display sizes: each notice alone, the on-screen display's line on the active head and on another and its dot on each, the line and the dot each with a notice, and the four notices a head shows at most (ADR-1401 D5, D7, D8, D9, vtium/vtium#156, vtium/vtium#169). A session that keeps ending as soon as it starts makes vtium exit with no notice under the open policy; under the closed policy vtium holds its VT and draws `notice::stopped()` on the boot display, which `notice-alone-stopped` draws. The small display is 800x480 in unifont's 8x16 cells. The large one has the 24x54 cell of a 7680x2160 display and is that display's top band, 3840x540 as 160 by 10 cells, where the bars are, since a whole 7680x2160 baseline would be 50 MB; unifont is drawn in it as vtium-config places a bitmap font in a larger cell, tripled on each cell's bottom rows. The words come from the console's own functions, and the console's own overlay draws them, so a reworded notice moves its baseline |
| `panic-800x480`, `panic-3840x540`, `panic-320x240`, `panic-640x400`, `panic-one-320x400`, `panic-images-640x400`, `panic-images-one-320x400`, and `notice-alone-partly` and `notice-alone-stopped`, each ending `-800x480` and `-3840x540` | The screen the display guard lights for a notice alone under the closed policy, with no session behind it and no cursor, so the box stands on an empty screen (ADR-1401 D1, D7, D9). The panic screen is the report on a closed vtium.conf whose sections are broken: its console line, that no display head can run, the file's first three errors with their lines, the count of the rest, and what to do next; on minspec's 320x240 floor it lists the errors that fit and counts the rest, as the notice screen draws a report. The panic screen also shows the maintainer's drawing of a panicked Tux, where the text still shows every line it shows without the drawing: on 800x480 to the left of the report, and on 3840x540 and 320x240 not at all, since neither has the rows. `panic-640x400` and `panic-one-320x400` are a build without image support on 80x25, and on 40x25 with a file of one error: the full ASCII drawing to the left of the text, and the small one centered above it. `panic-images-640x400` and `panic-images-one-320x400` are the same screens in a build with image support. That build draws the whole sprite in the full drawing's place, and the sprite cropped to its monitor in the small drawing's place. The others are a partly broken closed file's console line and the crash loop's notice, each alone. The panic screen comes from the start's own reading of a vtium.conf's bytes, and the partly broken file's line from its outcome's console line |
| `scheme-light-notice`, `scheme-light-osd`, `scheme-dark-notice`, `scheme-dark-osd`, `scheme-color-blind-safe-notice`, `scheme-color-blind-safe-osd` | The three other color schemes the example configuration carries for the notices and the on-screen display, `light`, `dark` and `color-blind-safe`, so they can be compared side by side with each other and with the default colors of `osd-minimal-notice-800x480` and `osd-full-800x480` (ADR-1401 D5). Each scheme draws twice over a shell session, 100 by 8 cells in unifont, `light` on a light terminal set by OSC 10 and 11: the notice that no keyboard was found with the minimal dot, which shows the notice's three colors and the on-screen display's text and box, and the full line alone, which shows the on-screen display's three. The colors come from the key table's schemes, which the example's lines are tested to set |
| `vitrified-320x240`, `vitrified-640x480` | The two `small-` screens drawn from the glyphs vtium-config's engine, the one the helper runs, generates from a frit naming each test font, filled as a default install fills a font set: GNU Unifont, the layer `unifont`, where its 8x16 glyphs fit the cell, then the built-in font's strike for the cell (ADR-1301 D2, ADR-1204 D2, vtium/vtium#126, vtium/vtium#145) |
| `builtin-floor` | The font floor: vtium with no font file at all, only its binary, on a 640x480 display. A login, a shell and each block the built-in font holds in its 8x16 strike, then characters it lacks, each as a hollow box as wide as its cells (ADR-1204 D1). Tier 3's `builtin-font/builtin-login` is the same floor on a real console |
| `ascii-unifont`, `bold-unifont`, `palette-unifont`, `inverse-unifont`, `cjk-unifont`, `box-unifont`, `underline-unifont`, `strike-unifont`, `deco-config-unifont`, `deco-force-unifont`, `combining-unifont`, `mosaic-unifont`, `legacy-unifont`, `emoji-unifont` | The outline-font text screens of the same names, byte for byte, in unifont, but for the outline `bold` screen's two lines of italic; `deco-config` and `deco-force` set `underline-color=196`, `strike-color=#00c0ff` and, for `deco-force`, `force-decoration-colors` |
| `underline-unifont-2x` | The `underline-unifont` screen in unifont at twice its size, in 16x32 cells: each double underline below the letters, in two lines one row thick |
| `link-hover-unifont`, `link-hover-unifont-1bit` | Links (OSC 8) with the pointer over one whose pieces on several rows share an id, under each style a cell can carry and wrapped from the last column, in color and on a 1-bit display: the hovered link's dashed underline (ADR-1002, "Drawing") |
| `link-overlay-unifont`, `link-overlay-cut-unifont`, `link-overlay-reverse-unifont` | A link (OSC 8) under the pointer with Ctrl held, the last under reverse video (DECSCNM): its address on the overlay row from the row's first column in the default colors inverted, over only the cells the address takes, on the bottom row with the pointer on the top row, and on the top row, cut at the row's end with `…`, with the pointer on the bottom row (ADR-1002, "Drawing") |
| `emoji-rgba` | Color glyphs from a premultiplied RGBA strike beside a 1-bit text strike at one cell: between letters and in bold, on colored backgrounds, reversed, under each underline and strike, the heart in its narrow presentation, an emoji the set lacks, and one wrapped from the last column (vtium/vtium#23) |
| `emoji-rgba-marks` | The color set's heart, which takes one cell, beside a selection and beside a block cursor: the edges it sends 1 pixel into a selected cell or into the cursor's cell keep the heart's own colors (ADR-1302 D5) |
| `pictures-kitty`, `pictures-kitty-right`, `pictures-selection`, `pictures-sixel`, `pictures-budget`, `pictures-tiled` | Pictures fed as kitty and sixel strings through the terminal's own handlers (ADR-1100, ADR-1303 D2): kitty pictures at their own size, shrunk by 1.5, 2.5, 4 and 8, grown by 2 and 3, and shrunk across while grown down, below the backgrounds, below the text and above it, opaque and half transparent, unturned and on a display turned right with odd margins, and under a selection; sixels made in a 10x20 cell and drawn in 8x16; a 160x64 display whose bound holds neither one picture's own pixels nor another's drawn copy; and pictures wider and taller than the 64-pixel textures the GPU path is held to for that screen |
| `pictures-kitty-below-backgrounds`, `pictures-kitty-below-text`, `pictures-kitty-above-text`, `pictures-kitty-half-transparent`, `pictures-kitty-half-transparent-over-opaque`, `pictures-selection-below-backgrounds`, `pictures-selection-below-text`, `pictures-selection-above-text`, `pictures-selection-half-transparent`, `pictures-selection-edge`, `pictures-kitty-shrunk`, `pictures-kitty-grown`, `pictures-kitty-fitted`, `pictures-kitty-half-transparent-scaled` | The interactions that `pictures-kitty` and `pictures-selection` draw together, each alone in a few unifont cells, so that a moved baseline names its cause (vtium/vtium#426). One picture at its own size sits below the cell backgrounds, below the text, or above the text, opaque or half transparent, over one text of colored and default cells. One screen puts a half transparent picture over an opaque one. Each of the four layer screens comes again with every cell of its picture selected, and the opaque picture above the text with four of its cells selected. On blank cells, pictures are shrunk, grown, fitted into a box of another shape, and a half transparent picture shrunk. `pictures-sixel` already shows one interaction, sixels made in a larger cell and shrunk, so it has no small screens beside it |

The two `small-` screens draw with the PSF fonts `tools/testfont` writes, read through vtium-font's PSF loader; the two `vitrified-` screens with the same fonts' glyphs generated by vtium-config's engine at each font's own cell, with GNU Unifont from the tree's `crates/vtium-font/data/unifont.hex` after them where it fits; `builtin-floor` with the built-in font alone; and `emoji-rgba` with a vitrified set `src/colorset.rs` builds in memory and reads as the store's sets are read: unifont's printable ASCII as a 1-bit strike, and a grin, a rocket and a heart as a premultiplied RGBA strike at the same 8x16 cell, each two cells wide with edges of partial alpha; no font file of the system's reaches tier 2. A self-test draws both `small-` screens from their fonts' generated glyphs with nothing after them and requires the PSF loader's pixels, so those baselines judge the engine too. Each screen sets its own size, display and orientation. Each is drawn with the default configuration and again with a cache of no glyphs, with the performance profile and with glyphs stored at 8 bits and at their drawn size, which ADR-1300 says change speed and never pixels: a drawing that differs is an error. Each is also drawn in the default configuration with its frames shown two more ways: by the pan, over buffers taller than the screen, and by the copy, from a ring in memory (ADR-1310 D6). Each must show what the redraw shows, and a drawing that differs is an error. A screen with a second part is drawn as four frames into two buffers, whose ages follow the swaps; both must hold the same picture at the end, and the picture a fresh renderer draws. A picture screen feeds its pictures after its bytes, and, when it has a second part, again before each later frame, the third after the second part, so a picture can move, go or be replaced between frames.

## The judge

A case is compared with its baseline exactly, outside any mask its sidecar gives. The comparison, its verdicts and its regions are tier 3's (`tools/tier3/t3img.py`), so the two tiers judge images one way. A sidecar `<name>.tol` beside a baseline holds `max_delta=`, `max_pixels=` and `mask=x0,y0,x1,y1` lines, masks end-exclusive; no sidecar means exact.

| Status | When |
|---|---|
| `pass` | identical outside the masks |
| `near` | different within both of the sidecar's limits |
| `pending` | a screen `pending.tsv` lists |
| `unapproved` | a baseline in `unapproved.tsv`, not yet reviewed: compared, and the status it would get noted, never failing |
| `not-run` | a screen only the GPU path draws, in a run that has no GL to draw it on, with the reason: a build without the `gpu` feature, or a run that could not set llvmpipe up, which fails on that error of its own. A case not run is never a pass, and the summary counts it apart from the judged cases |
| `fail` | different past the tolerance |
| `missing` | no baseline, or a baseline no screen draws |
| `error` | the screen did not draw, or its baseline or sidecar was refused |

Each list is checked before any case runs: a pending row that a screen draws or whose baseline `baselines/` holds, an unapproved baseline no screen draws, two screens of one name, and a baseline of a screen only the GPU path draws that is judged against a drawing, are each refused.

Refused rather than judged: a PPM that is not P6 with a maxval of 255, with a side of 0 or past 16384, or with a raster shorter or longer than its header says; a sidecar line that is not `key=value`, an unknown or repeated key, a value that is not a decimal number, a `max_delta` past 255, one limit at 0 with the other not, and a mask that is empty, inverted or reaches past the baseline. A mask that hides no difference is noted in the report.

## Requirements and test configurations

Each screen traces to the requirements it verifies (ADR-1503 D11), in its row in `src/screens/traces.rs`. A requirement is a row of ADR-1000's tables, such as `sgr.strike` or `DEC-1049`, or a numbered decision of a record, such as `ADR-1310 D10`, the ids tier 1's covers tags name. A row's ids come from the screen's description, its comments, its name and the records it cites. A screen they give no requirement for is an orphan, and its row says so: today `redraw`, `redraw-unifont` and the two `notice-oneshot-` screens.

A screen draws in one test configuration of its own, and its row says why wherever it leaves the default: a display of its own, a size in pixels set apart from its grid's, turned or 1-bit; a font other than unifont at 16 pixels; or a grid wider than 40 columns or taller than 25 rows. Where the GPU path does not draw a screen yet, `trace::gpu_waits` gives the reason, and a screen only the GPU path draws says why in its kind (`screens::Judge`).

`tier2 run` checks the rows before any case runs, prints how many screens trace to a requirement and names the orphans. It refuses to run when a screen has no row, a row names no screen, an id names no row of ADR-1000's tables and no decision of a record, a screen leaves the default on an axis and states no reason, or a row states a reason for an axis the screen keeps at its default.

## The test cases

After its screens, `tier2 run` draws each test case of the test repository, `tools/testcases/`, in each of its test configurations, and judges each drawing against its image baseline (ADR-1503 D11). A test case draws its bytes, `Fixture::placed(0, 0)`, on a fresh terminal of its fixture's own size, with the cursor hidden. So an isolated test case, which changes the whole screen, leaves nothing to the next. A test case that judges the grid's right edge has its last column on the grid's last. The report names each case `<configuration>/<id>`, such as `outline/attributes/strike`. The run prints the test cases' count on a line of its own, after the screens' count.

The test configurations are the rows of `configurations.tsv`, which `src/testcases.rs` reads and refuses when a row is malformed. Each configuration is a font at a height, a display's depth, and whether the GPU path draws too. Each test case runs in every configuration, unless its file narrows them with `configurations` and its reason. In each configuration it leaves out, the report shows it as `skip`, with that reason, and it fails nothing. A test case's list may name a configuration that tier 2 does not hold, such as one of tier 3's. Each configuration varies one axis from `unifont`:

| Configuration | Font and cell | Depth | Paths | What it varies |
|---|---|---|---|---|
| `unifont` | GNU Unifont as vtium compiles it in, at 16 pixels, 8x16 | color | CPU and GPU | nothing: tier 2's default for its screens |
| `unifont-1bit` | as `unifont` | 1-bit | CPU | the display's depth |
| `outline` | the test font set of outline fonts at 16 pixels, DejaVu Sans Mono's 9x16 | color | CPU and GPU | the font: outline glyphs, Noto's fonts for Hebrew, Arabic and CJK, and color emoji |
| `tier3-text-19` | tier 3's font set `tier3-text` at 19 pixels, 10x19 | color | CPU and GPU | the font and the cell, as tier 3's `2d-1280x800`, `2d-1366x768-potato` and `2d-7680x2160` draw them |
| `tier3-text-38` | `tier3-text` at 38 pixels, 20x38 | color | CPU and GPU | the font and the cell, as tier 3's `2d-7680x2160-font32` draws them |

In a configuration whose paths name the GPU, the GPU path draws each test case on Mesa's llvmpipe, as the case `<configuration>/<id>@gpu`. That drawing is judged exactly against the CPU path's, as every screen's GPU case is today. A 1-bit display waits for present's depth reduction, so `unifont-1bit` names the CPU alone.

Tier 3 has six 2D variants that draw every screen, and the two `tier3-text-` configurations are the grids of four of them. Tier 3's `vtium.conf` names the font set `tier3-text` at 16 points, and `vtium-font32.conf` at 32, both at 86 DPI: that is 19 and 38 pixels. A display's size moves where tier 3 centres its grid, and not what a cell draws, so the three variants at 19 pixels share one configuration. `tier3-text` is DejaVu Sans Mono's four faces, Noto Sans CJK SC and Noto Color Emoji, as `tools/tier3/guest/frits/tier3-text.vtfrit` names them. Tier 2 draws it from its own pinned copies of those fonts. So DejaVu Sans Mono draws the Hebrew and Arabic it holds, and the built-in font draws the rest, as in the guest. Tier 3 crops its capture to a test case's cells, and compares the crop with the baseline of its variant's configuration. Tier 2 draws no configuration yet for the other two variants. `2d-potato-min` draws Terminus, the minspec console's font when none is named, and tier 2 does not fetch its files. `2d-potato-min-psf` draws kbd's `default8x16`, a file of the guest's.

The baselines are vtium's own and live in the test repository, as `tools/testcases/baselines/tier2/<configuration>/<id>.ppm`. Each is judged exactly, unless a sidecar `<id>.tol` beside it says otherwise, as for a screen. `tools/testcases/baselines/tier2/unapproved.tsv` lists every baseline the maintainer has not approved, and the approval page shows them beside tier 2's own (`make picture-sheet`). A case whose baseline is missing fails the run, and its note names `make tier2-record`. That target draws each missing baseline once on the CPU path, and adds its row to `unapproved.tsv` with the reason `REASON` gives. The default reason is `drawn by tier 2 on DATE; waits for the maintainer's eye`, with the day's date. It never writes over a baseline that exists: a baseline that moves is removed by hand first, in a baseline commit of its own. A baseline that no test case draws in its configuration is `missing` too. An unapproved row that names no case the run draws stops the run before any case runs.

Many test cases draw what tier 2's screens in the design note's groups 1 to 13 draw (`docs/design-notes/alpha16-test-inventory.md`). Each screen in the table below can be retired once the baselines of the test cases beside it are approved, and until then it stays. The screens of those groups that the table leaves out draw what no test case draws:

- a configured decoration color: `deco-*`;
- blinking: `rapid-blink-*`;
- a shipped color scheme: the named `palette-*`, `scheme-*` and `light-theme-1bit`;
- line spacing: `*-spaced*`;
- a symbol font fitted to its cell: `glyph-fit*`;
- a vitrified set: `emoji-rgba*`;
- the width method: `vs16-wcwidth`;
- the other right-to-left screens and the other line size screens;
- frames drawn over time: `scroll-*` and `slide-*`.

| Test cases | Screens they draw again (group) | What only the screens draw |
|---|---|---|
| `attributes/strike` | `strike`, `strike-unifont` (1) | strikes in color, on a background, in bold and over spaces |
| `attributes/underline-styles`, `attributes/underline-colors` | `underline`, `underline-unifont`, `underline-unifont-2x`, `underline-unifont-1bit` (2) | underlines on a background, in reverse and in bold |
| `escapes/overline` | `overline`, `overline-unifont` (3) | overlines over accented capitals, reversed and over spaces |
| `attributes/each` | `bold`, `bold-unifont` (4) | bold in red, green and blue, and bold italic |
| `attributes/conceal` | `conceal`, `conceal-unifont` (4) | concealed overlines and bold italic |
| `color/reverse-dim` | `inverse`, `inverse-unifont` (4) | none |
| `color/sixteen`, `color/backgrounds`, `color/256`, `color/24-bit` | `palette`, `palette-unifont`, `palette-unifont-1bit` (6) | the 24-bit gradient |
| `sprites/boxes` | `box`, `box-unifont` (8) | none |
| `sprites/blocks` | `blocks` (8) | blocks stacked across many rows |
| `sprites/braille`, `sprites/legacy` | `mosaic`, `mosaic-unifont`, `legacy`, `legacy-unifont`, `legacy-unifont-1bit` (8) | every Braille pattern, sextant and octant in codepoint order |
| `text/ascii` | `ascii`, `ascii-unifont` (outside the groups) | none |
| `text/cjk` | `cjk`, `cjk-unifont` (9) | wide text in bold and in reverse |
| `text/combining` | `combining`, `combining-unifont` (9) | marks underlined, struck and in bold |
| `emoji/emoji` | `emoji`, `emoji-unifont`, `emoji-mono`, `vs16`, `vs16-unifont` (9) | emoji under underline, strike and reverse |
| `screen/bidi` | `bidi-mixed`, `bidi-mixed-1bit` (11) | none |
| `screen/double-size` | `lines-dwl`, `lines-dhl`, `lines-mixed` and their `-unifont` twins (12) | color and a selection on double-size lines |

## The GPU path

`run` judges each screen on the GPU path too, as the case `<screen>@gpu`, when tier 2 is built with its `gpu` feature, which `make tier2` turns on. It draws on Mesa's llvmpipe, through vtium-platform's software context and vtium-gpu's adapter, which the console names as `vtium::gpu::PlatformGl`, and a run that cannot set llvmpipe up reports one `error` case and fails; CI's tier2 job installs Mesa's EGL and llvmpipe for it. A GPU case passes when its drawing equals the CPU path's, is `near` within its sidecar, fails past it, and is `pending`, with the reason, for a screen the GPU path does not draw yet; its drawing and difference go to `out/actual/` and `out/diff/` under the case's name. The GPU path is judged against the CPU path's drawing of the same screen, which the run judges exactly against the screen's baseline (ADR-1303 D1, "How the GPU path is judged"). `src/gpu.rs` draws each screen as `draw` does, in every configuration that must draw the same bytes, through `Renderer::draw_gpu`: into two buffers the GL makes in memory, whose ages follow the swaps, a second part fed after two frames, and the console's overlay in a frame of its own after the last, as the GPU path takes it from the console. It reads the buffer shown last back and compares it with the CPU path's drawing within the GPU path's own sidecar, `gpu/<screen>.tol`; the baseline's sidecar never judges the GPU path, and no mask hides a GPU difference. Each GPU sidecar is exact for now, `max_delta=0` and `max_pixels=0`: the maintainer decided on 2026-11-03 to judge the GPU path exactly while every screen it draws measures no difference from the CPU path's drawing on llvmpipe. Each of them measures none, the picture screens among them. A picture screen is judged a second time as `<screen>@gpu-copy`, with each picture at another size drawn from the CPU path's copy (ADR-1303 D2): that case reads no sidecar and is always judged exactly, since the copy step's textures hold the CPU path's pixels. A self-test holds each sidecar to that, so a sidecar that widens fails until the decision and the test change with it. The sidecars stay unapproved: ADR-1303 proposed a starting tolerance of 1 level and 3 per cent of a screen's pixels for GPUs that round differently, and a GPU that needs it brings that question back to the maintainer.

The GPU path draws every orientation in color; a 1-bit screen waits for present's depth reduction. The GPU path composes glyph ink that passes its cell as the CPU path does (ADR-1306 D9), so the ink screens' GPU cases are judged like the rest. A screen drawn with a vtlook's color filters draws through present's color step, which samples the same color table as the CPU path. `trace::gpu_waits` says so for each. The console's overlay reaches the GPU path upright, in the text's view, as it takes it from the console: each area the CPU path's overlay covers is mapped back into the view (`Surface::view_area`), and each of its pixels read from the display pixel the CPU path turned it to (`Surface::place`). A self-test draws a notice and the focus mark at the three turns on llvmpipe, on the CPU path's pixels. The self-tests draw through the whole GPU path on the tests' stand-in GL, which draws nothing and reads back zeros, and see the comparison fail: the judge sees a GPU path that draws nothing.

### The shaders

A screen whose vtlook holds spatial filters draws them on the GPU path through the chain of the shader files vtium ships, `crates/vtium/install/shaders/`. Each file is read by vtium-settings's shader reader and joined by vtium-gpu's `chain`, as the console builds a display's chain. A pipeline that drops the vtlook's filters, because the driver refused a shader, makes the case an error, so the built-in vtlook never passes for the look.

Scanlines and the mask draw on the CPU path too, through vtium-render's Rust versions, so their screens are cases like the others: the CPU path judged against a baseline, and the GPU path against the CPU path's drawing (ADR-1304 D3). Sharpen, curvature and glow draw on the GPU path alone, so their screens are of a kind of their own, `screens::GPU_ONLY`, each reported as `<screen>@gpu` and judged one of three ways:

| Judge | Screens | Against |
|---|---|---|
| Rust reference | `look-sharpen`, `shader-sharpen-strong` | `src/reference.rs`'s sharpen applied to the CPU path's drawing of the screen with no vtlook, within the sidecar in `gpu/` |
| Baseline | `shader-curvature`, `shader-curvature-strong`, `shader-glow`, `shader-glow-wide`, `look-crt` | their own baselines in `baselines/`, drawn on llvmpipe, unapproved until the maintainer reviews them |
| One tile | `shader-tiles-sharpen`, `shader-tiles-crt` | the same screen drawn in one tile, while this drawing holds the largest texture to 256 pixels, so the upright frame and each pass's frame are drawn in two tiles that overlap by twice the chain's reach (ADR-1304, Verification, "The reach holds across tiles") |

A run with no GL reports each of these as `not-run`, with the reason. The shader screens draw the shader card, 48 by 14 cells of DejaVu Sans Mono with the 16 colors, the 256-color cube, the gray ramp, a gradient, line drawing, text and the pointer; `shader-plain` is the card with no vtlook.

### The frame clock

Roll and afterglow draw on the frame clock. Their screens draw several frames at ticks the screen sets, with no clock at all, so every picture repeats (ADR-1305, Verification, "Tier 2"). Before each frame, `src/gpu.rs` sets the frame's tick on the pipeline through `Pipeline::set_tick`, as the head does, and reads back the picture the display shows after it. The screen's picture is its frames stacked from the top, with a gray band 4 pixels high between two frames. Each screen is a `screens::GPU_ONLY` screen judged `Judge::Clock`, and gives two cases:

| Case | Judged against |
|---|---|
| `<screen>@gpu` | its own baseline in `baselines/`, drawn on llvmpipe, unapproved until the maintainer reviews it |
| `<screen>@gpu-formula` | tier 2's own Rust version of the shader's formula in `src/reference.rs`, applied to the CPU path's drawing of the same screen through the same ticks and, for afterglow, the same sequence of frames (`src/clock.rs`), within the sidecar in `gpu/`, which is exact |

| Screen | What it draws |
|---|---|
| `clock-roll` | roll at its defaults over 40 by 12 cells in unifont, at time 0 and frame 0, 0.5 s and frame 30, and 3599.9 s and frame 4294967295 |
| `clock-afterglow` | afterglow at its defaults over 32 by 4 cells in unifont, through 8 frames at 60 frames a second from an empty history, a line of text in the first two and erased before the third |

vtium-settings's vtlook reader knows a spatial filter by a declaration built into vtium-render, or by its shader file in a folder on disk. Roll and afterglow declare themselves only in their files' headers. So `src/clock.rs` builds each screen's vtlook from the shader file's header, with every parameter at its declared default, as the reader would from a folder that holds the file.

Afterglow takes the larger of its input and its faded last frame, so its frames are the same whether an empty history reads as the current frame or as zero. `tests/clock.rs` therefore draws a shader that draws only its last frame, through afterglow's frames. From an empty history every frame shows the first frame's input, and a version that reads zero from an empty history fails (ADR-1305 D2).

### The slide

On a console with smooth scrolling on, the GPU path draws the grid's rows moved by the slide's lag, from a ring of the rows it drew, through the row slot (ADR-1310 D5). Tier 2 builds vtium-render with its `smooth-scroll` feature under `gpu`, so the slide's screens draw through the same path. Before each frame, `src/gpu.rs` sets the frame's lag on the renderer through `Renderer::set_slide`, as the head does, and reads back the picture the display shows after it. A screen that never sets a lag draws as it did before. The screen's picture is its frames stacked from the top, with a gray band 4 pixels high between two frames, as on the frame clock. Each screen is a `screens::GPU_ONLY` screen judged `Judge::Slide`, and gives two cases:

| Case | Judged against |
|---|---|
| `<screen>@gpu` | its own baseline in `baselines/`, drawn on llvmpipe, unapproved until the maintainer reviews it |
| `<screen>@gpu-model` | tier 2's model of the slide in `src/slide.rs`, within the sidecar in `gpu/`, which is exact |

The model builds each frame from the CPU path's drawings of the screen at rest, before its second part and with both parts. A frame at rest is the drawing at rest. A frame with a lag after a line feed on the bottom row is the drawing after the line feed, with the grid's columns moved down by the lag, and the bottom of the row the line feed took off the screen above them, from the drawing before it. The columns beside the grid stay as at rest. The model covers one line's slide, a lag from 0 to a row's height, with the grid unturned at the display's bottom. Its screen keeps no scrollback, so the spare lines show the border's color at rest on both paths.

| Screen | What it draws |
|---|---|
| `slide-half-row` | 32 by 5 cells in unifont at the bottom of a 261x87 display: the screen at rest, then a line feed on the bottom row drawn half a row, 8 lines, into its slide, then the screen at rest |

`tests/slide.rs` judges the screen against the model on llvmpipe, and draws it twice for the same pixels. The same frames drawn with no lag fail the model.

On the CPU path the pan and the copy draw the slide (ADR-1310 D6). The rows are drawn where they lie at rest, and before each frame `src/draw.rs` sets the frame's lag through `Renderer::set_ring_lag`, as the head does: the pan then shows its window over the taller buffer moved by the lag, and the copy copies its window moved by the lag. Tier 2 builds vtium-render with `smooth-scroll` in every build for this. A screen whose `slide` field holds its steps draws its frames through the pan, after both buffers show the screen at rest, as a console's buffers do, and the copy must draw the same picture. It is an ordinary screen of `screens::CASES`, judged against its own baseline, and its `@gpu` case draws the same steps through the GPU path's row slot.

| Screen | What it draws |
|---|---|
| `slide-half-row-cpu` | The frames of `slide-half-row`, on the CPU path |

`tests/slide_cpu.rs` judges the screen against the model, which it matches exactly, and its baseline equals `slide-half-row`'s byte for byte. The same frames drawn with no lag fail the model.

### Shaders written for Ghostty

vtium runs a shader written for Ghostty's `custom-shader` as its author wrote it, on the desktop OpenGL context of the GPU path (ADR-1304 D20). The Ghostty screens draw two such files from `ghostty/` over the shader card. They are the only two files of the collection the survey measured whose licenses let vtium's tree hold them. Each screen is a `screens::GPU_ONLY` screen judged `Judge::Ghostty`. Its display's pipeline is set up through the console's own set-up of a Ghostty shader, `vtium::gpu::ghostty::pipeline`. That set-up translates the file for llvmpipe's desktop context at every set-up, links it, and gives the shader's translation report from the linked program's active uniforms. Its chain holds the author's file in one piece, as the console's vtlook gives it to the render thread. The case `<screen>@gpu` is judged against its own baseline, drawn on llvmpipe and unapproved until the maintainer reviews it.

Each screen pins its shader's translation report under llvmpipe, as ADR-1304 D20's "the reports as a test" asks. A set-up that logs a warning is an error: a refused file, a GPU without desktop OpenGL, or a frame too large for one tile, each of which leaves the display on the built-in vtlook. A report that differs from the pinned one is an error too, so new support that removes a line, or a regression that brings one back, shows in a reviewed change.

| Screen | What it draws |
|---|---|
| `ghostty-crt` | `crt.glsl`, Timothy Lottes's CRTS as adapted for Ghostty, which reads no time: one frame. Its report is empty |
| `ghostty-vhs` | `vhs.glsl`, a worn VHS tape on a CRT, which reads `iTime`, so its display draws on the frame clock: three frames at fixed ticks, 0 s, 2.5 s and 12 s, stacked from the top as the frame clock's screens stack theirs. Its report is empty |

`tests/ghostty.rs` checks that each file is its author's by its SHA-256, which `screens::ghostty::SHA256` pins, and that each shader loads on llvmpipe with its pinned report. It also checks that a report other than the pinned one, and a file without `mainImage`, are errors.

`tier2 ghostty FILE.glsl...` draws any shader written for Ghostty over the shader card the same way, at time 0, judging nothing. It prints whether each file loaded and the lines of its translation report, and writes each drawing to `out/ghostty/NAME.ppm`. A person who has a Ghostty shader can see there what vtium draws with it, and attach the report to a bug report. On 2026-12-08 it drew 16 files of hackrdotsh/ghostty-shaders at 6b3e4d1c unchanged: bettercrt, bloom, crt, cursor_blaze, cursor_lightning, dither, drunkard, glitchy, in-game-crt, negative, retro-terminal, smear_cursor_blocks, sparks-from-fire, starfield, tft and vhs. The three cursor shaders report the cursor's uniforms, which read 0 until vtium gives shaders the cursor (vtium/vtium#498).

## The wire option

Under the privilege split, a session process writes each frame of its console's screen into a screen file, and the compositor draws from its own copy of the rows it reads back (ADR-1400 D4). With the wire option, `T2_WIRE=1` in the environment or `--wire` on `run` or `render`, every frame of every screen crosses that path before it draws, on the CPU path and on the GPU path. vtium's encoder, `vtium::term::wire`, writes the terminal's frame into a screen file, and the frame message crosses as its 64 bytes. vtium's mirror, `vtium::head::mirror`, then reads the rows, the palette, the placements, the rows above the screen and the labels of link hints back, checks each of them, and gives the snapshot that each display draws from, with ages of its own. The run judges each screen against the same baseline, so any part of a frame that the encoder drops or the mirror reads wrongly fails the screens that show it.

Two parts stand in for the compositor's own, which later cards build. The pictures a frame places are held in a store with one entry for each placement, so the pixels never cross a memory file, while each placement's place, size and crop do. The overlay row, which the compositor draws from the address that a copy of the hovered link answers, is read from the terminal.

The option needs tier 2's `wire` feature, which builds vtium with `session-processes`, `images` and `scroll-pan`. The `gpu` feature turns it on, so `make tier2` builds it. A run that asks for the option from a build without it refuses to run.

## vtium's baselines

The baselines in `baselines/` are reviewed vtium output, kept byte for byte as the operator accepted them, which judge vtium as the copied baselines do; `baselines/README.md` gives who drew each and what it shows. No tool here draws a baseline. A new screen's baseline is vtium's output, lands in a commit of its own, and stays in `unapproved.tsv` until the operator has reviewed it.

Moving a baseline is a change to the judge: it lands in a commit of its own, with each moved value listed.

## Not yet

- **PNG.** Tier 3's baselines are PNG, which tier 3's own `t3img.py` reads; tier 2's compare reads PPM only, and reading PNG is its next step should it judge a tier 3 baseline.
- **fbdev.** vtium draws fbdev's XRGB8888 framebuffer with the same renderer and the same pixels as drm2d; other layouts are converted by `vtium-platform`, whose tests hold the conversion (vtium/vtium#18).
- **The GPU path's 1-bit screens.** `trace::gpu_waits` keeps them pending until present reduces the depth (ADR-1301). See [the issue that draws 1-bit displays on the GPU path](https://github.com/vtium/vtium/issues/460).
