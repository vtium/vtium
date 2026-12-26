# docs/figures

The figures of vtium's documentation pages outside the decision records, which keep theirs beside them.

| Path | What it is | How it is made |
|---|---|---|
| `welcome.png` | [About VTium](../index.md) shows the Earth, greetings in twelve languages, and the waiting shell prompt. | VTium on a Linux console, captured over HDMI as described below. |
| `concepts-pieces.svg` | [concepts/suite.md](../concepts/suite.md): vtium's suite, which pieces run as root, which as nobody and which as the user, the pty between vtium and the session, the two helpers that vtium starts, the font helper over two pipes and the image helper over a socket pair, and the one sudo of each install of vtium.conf or a frit | Written by hand, its claims in `concepts-pieces.claims.tsv`; `rsvg-convert concepts-pieces.svg -o OUT.png` renders it to check |
| `concepts-vt-handover.svg` | [concepts/start-up.md](../concepts/start-up.md): who holds the display and the input across a VT switch away and back; the showcase also shows it on its page displays and VTs, as `showcase-borrowed.tsv` lists | Written by hand, its claims in `concepts-vt-handover.claims.tsv`; `rsvg-convert concepts-vt-handover.svg -o OUT.png` renders it to check |
| `concepts-works-processes.svg` | [concepts/how-vtium-works.md](../concepts/how-vtium-works.md): the processes that run with vtium, the user each runs as, the console's threads, the crates in each, and the channels between them | Written by hand, its claims in `concepts-works-processes.claims.tsv`; `rsvg-convert concepts-works-processes.svg -o OUT.png` renders it to check |
| `concepts-works-vt.svg` | [concepts/how-vtium-works.md](../concepts/how-vtium-works.md): the VT's life as a state machine, from vtium's start through switches away and back to its end, and what systemd does after each exit | Written by hand, its claims in `concepts-works-vt.claims.tsv`; `rsvg-convert concepts-works-vt.svg -o OUT.png` renders it to check |
| `concepts-works-session.svg` | [concepts/how-vtium-works.md](../concepts/how-vtium-works.md): one console's session as a state machine: its start, its restarts, oneshot, the respawn limit, and a restart of vtium | Written by hand, its claims in `concepts-works-session.claims.tsv`; `rsvg-convert concepts-works-session.svg -o OUT.png` renders it to check |
| `concepts-works-flow.svg` | [concepts/how-vtium-works.md](../concepts/how-vtium-works.md): one key and one byte of output through the crates, and which thread runs each step | Written by hand, its claims in `concepts-works-flow.claims.tsv`; `rsvg-convert concepts-works-flow.svg -o OUT.png` renders it to check |
| `concepts-heads-parts.svg` | [concepts/heads.md](../concepts/heads.md): one head and what it is made of: the keyboard and mouse a rule sends to it, a roaming keyboard, its look, its consoles with one shown, and the two displays it shows on; the showcase also shows it on its page displays and VTs, as `showcase-borrowed.tsv` lists | Written by hand, its claims in `concepts-heads-parts.claims.tsv`; `rsvg-convert concepts-heads-parts.svg -o OUT.png` renders it to check |
| `concepts-heads-mirror.svg` | [concepts/heads.md](../concepts/heads.md): one head mirrored on two displays of different sizes, with one grid, beside two heads on the same displays, each with a grid of its own; the showcase also shows it on its page displays and VTs, as `showcase-borrowed.tsv` lists | Written by hand, its claims in `concepts-heads-mirror.claims.tsv`; `rsvg-convert concepts-heads-mirror.svg -o OUT.png` renders it to check |
| `concepts-heads-keyboards.svg` | [concepts/heads.md](../concepts/heads.md): the active head and a roaming keyboard that follows it, a keyboard a rule gives to a head, and an isolated head whose VT keys reach its session as plain keys | Written by hand, its claims in `concepts-heads-keyboards.claims.tsv`; `rsvg-convert concepts-heads-keyboards.svg -o OUT.png` renders it to check |
| `concepts-heads-life.svg` | [concepts/heads.md](../concepts/heads.md): one head's life as a state machine: waiting, running, dark, the hang-up, ended under oneshot, and vtium giving up | Written by hand, its claims in `concepts-heads-life.claims.tsv`; `rsvg-convert concepts-heads-life.svg -o OUT.png` renders it to check |
| `concepts-heads-policy.svg` | [concepts/heads.md](../concepts/heads.md): what the open and the closed policy do with a keyboard that a rule names and with one that no rule names | Written by hand, its claims in `concepts-heads-policy.claims.tsv`; `rsvg-convert concepts-heads-policy.svg -o OUT.png` renders it to check |
| `concepts-fonts-path.svg` | [concepts/fonts.md](../concepts/fonts.md): how a font reaches the console: the Fonts tab's tree, where Space activates a family or one style, Activate needed fonts, a new font set whose text font brings its family's Bold and Italic, a look naming the font set, Save installing batch.conf, the frit and vtium.conf with one sudo, a package's list activating fonts too, the console reading the frit and the batch and holding the built-in fonts and the glyph store, the font helper drawing glyphs as nobody from the active files only, and look use trying a look, and so its font set, through OSC 50 | Written by hand, its claims in `concepts-fonts-path.claims.tsv`; `rsvg-convert concepts-fonts-path.svg -o OUT.png` renders it to check |
| `config-files.svg` | [concepts/using-vtium.md](../concepts/using-vtium.md): the configuration's files and who owns each: /etc/vtium's vtium.conf, batch.conf, batch.d, frits, vtlooks and color schemes, the packages' lists and fonts, and your draft in vtium-config; the one sudo of Save that installs; a hand edit checked with vtium check-config; what vtium checks before it reads a file, the trust rule among it; and when vtium, the font helper and your session read each file | Written by hand, its claims in `config-files.claims.tsv`; `rsvg-convert config-files.svg -o OUT.png` renders it to check |
| `config-document.svg` | [concepts/using-vtium.md](../concepts/using-vtium.md): vtium-config's document as a state machine: the same as installed, changed and not saved, Undo and Redo, Save's review, installing with one sudo, a file changed on disk, which Save's review counts against and Save installs over, what counts as one change, and how to keep or discard the draft on exit | Written by hand from the code in [vtium-config's repository](https://github.com/vtium/vtium-config); `rsvg-convert config-document.svg -o OUT.png` renders it to check |
| `concepts-seats-tree.svg` | [concepts/seats-and-sessions.md](../concepts/seats-and-sessions.md): the setups vtium runs in as a tree: the build, then the init system and the seat manager, then direct or seat mode, and what your login gets at each leaf | Written by hand, its claims in `concepts-seats-tree.claims.tsv`; `rsvg-convert concepts-seats-tree.svg -o OUT.png` renders it to check |
| `concepts-start-up-path.svg` | [concepts/start-up.md](../concepts/start-up.md): vtium from the package that installs it to your session, step by step, and what systemd does when vtium fails under the open and the closed policy | Written by hand, its claims in `concepts-start-up-path.claims.tsv`; `rsvg-convert concepts-start-up-path.svg -o OUT.png` renders it to check |
| `why-vtium-boot.svg` | [why-vtium.md](../why-vtium.md): where vtium sits in a Linux machine's boot, beside the kernel's console alone, with the getty fallback | Written by hand; `rsvg-convert why-vtium-boot.svg -o OUT.png` renders it to check |
| `why-vtium-spectrum.svg` | [why-vtium.md](../why-vtium.md): the displays vtium's test card is drawn at, from 320x240 to 2560x1440, to scale, with each one's cells, grid, test card fonts and measured memory, and the minspec build and a build with more features each spanning every size | Written by hand, its claims in `why-vtium-spectrum.claims.tsv`; `rsvg-convert why-vtium-spectrum.svg -o OUT.png` renders it to check |
| `why-vtium-glass.svg` | [why-vtium.md](../why-vtium.md): glassmaking's raw materials, frit, melting and glass beside vtium's font files, font set, vtium-font-helper, and glyphs | Written by hand; `rsvg-convert why-vtium-glass.svg -o OUT.png` renders it to check |
| `showcase-rtl-paragraphs.svg` | [showcase/scripts-and-emoji.md](../showcase/scripts-and-emoji.md): a right-to-left paragraph in four steps: SCP 2, then a Hebrew word written in reading order and drawn from the right edge with the cursor moving leftward, then Latin letters and digits that read left to right inside it | Written by hand, its claims in `showcase-rtl-paragraphs.claims.tsv`; `rsvg-convert showcase-rtl-paragraphs.svg -o OUT.png` renders it to check |
| `showcase-synchronized-output.svg` | [showcase/styles-and-modes.md](../showcase/styles-and-modes.md): a frame sent in pieces inside mode 2026, the terminal's screen and the display at each of three steps, the display changing once, when the frame ends | Written by hand, its claims in `showcase-synchronized-output.claims.tsv`; `rsvg-convert showcase-synchronized-output.svg -o OUT.png` renders it to check |
| `showcase-osc52-copy.svg` | [showcase/input-and-pointer.md](../showcase/input-and-pointer.md): a program copying text with OSC 52, vtium keeping it as its selection, a paste with Shift+Insert or the middle button, and no reply to a program that asks to read it | Written by hand, its claims in `showcase-osc52-copy.claims.tsv`; `rsvg-convert showcase-osc52-copy.svg -o OUT.png` renders it to check |
| `concepts-screen-palette.png` | [concepts/what-vtium-is.md](../concepts/what-vtium-is.md): tier 2's `palette-unifont` screen as vtium draws it | Drawn by vtium's own renderer, below |
| `concepts-screen-cjk.png` | [concepts/what-vtium-is.md](../concepts/what-vtium-is.md): tier 2's `cjk-unifont` screen as vtium draws it | Drawn by vtium's own renderer, below |
| `concepts-screen-underline.png` | [concepts/what-vtium-is.md](../concepts/what-vtium-is.md): tier 2's `underline-unifont` screen as vtium draws it | Drawn by vtium's own renderer, below |
| `concepts-screen-small-320x240.png` | [concepts/what-vtium-is.md](../concepts/what-vtium-is.md): tier 2's `small-320x240` screen, minspec's display floor | Converted from tier 2's baseline, below |
| `concepts-screen-small-640x480.png` | [concepts/what-vtium-is.md](../concepts/what-vtium-is.md): tier 2's `small-640x480` screen | Converted from tier 2's baseline, below |
| `concepts-judged-golden-crop.png` | [concepts/how-vtium-is-judged.md](../concepts/how-vtium-is-judged.md): the row of tier 2's `small-320x240` baseline that holds `notes.txt`, cropped and enlarged 8× | Cropped from tier 2's baseline, below |
| `concepts-judged-actual-crop.png` | [concepts/how-vtium-is-judged.md](../concepts/how-vtium-is-judged.md): the same row as vtium draws it with one letter planted, `notas.txt`, cropped and enlarged 8× | Cropped from a tier 2 run with the planted letter, below |
| `concepts-judged-diff-crop.png` | [concepts/how-vtium-is-judged.md](../concepts/how-vtium-is-judged.md): the same row of the diff image that tier 2 writes for that run, three pixels in red, cropped and enlarged 8× | Cropped from the same run, below |
| `concepts-judged-diff.png` | [concepts/how-vtium-is-judged.md](../concepts/how-vtium-is-judged.md): that whole diff image at its real size, 320×240 | Converted from the same run, below |
| `concepts-flow-default.png` | [concepts/flows.md](../concepts/flows.md): vtium-config's Flow view of the built-in configuration | Drawn from the TUI baseline `flow-default-120x32`, below |
| `concepts-flow-kiosk-admin.png` | [concepts/flows.md](../concepts/flows.md): the Flow view of [heads/kiosk-admin.conf](../heads/kiosk-admin.conf) on a machine with both its displays and two keyboards | Drawn from the TUI baseline `flow-kiosk-admin-120x32`, below |
| `concepts-flow-stations.png` | [concepts/flows.md](../concepts/flows.md): the Flow view of [heads/stations.conf](../heads/stations.conf) on a machine with its three displays and a keyboard and mouse on each station's port | Drawn from the TUI baseline `flow-stations-120x32`, below |
| `concepts-flow-two-vts.png` | [concepts/flows.md](../concepts/flows.md): the Flow view of two display groups on VT 3 and VT 4, both showing every display | Drawn from the TUI baseline `flow-shared-vts-120x32`, below |
| `concepts-notice-head-file-two.png` | [concepts/start-up.md](../concepts/start-up.md): vtium's notice that it does not use vtium.conf and runs the built-in configuration, over a shell session | Converted from tier 2's baseline `notice-head-file-two-800x480`, below |
| `concepts-notice-head-file.png` | [concepts/start-up.md](../concepts/start-up.md): vtium's notice that vtium.conf has errors and vtium runs the parts without errors, over a shell session | Converted from tier 2's baseline `notice-head-file-800x480`, below |
| `concepts-notice-alone-partly.png` | [concepts/start-up.md](../concepts/start-up.md): the same notice alone on the boot display, under the closed policy, with no session behind it | Converted from tier 2's baseline `notice-alone-partly-800x480`, below |
| `concepts-notice-no-keyboard.png` | [concepts/start-up.md](../concepts/start-up.md): vtium's notice that it found no keyboard at start, over a shell session | Converted from tier 2's baseline `notice-no-keyboard-800x480`, below |
| `concepts-notice-oneshot.png` | [concepts/heads.md](../concepts/heads.md): vtium's notice that a session ended under `oneshot`, over the session's last screen | Converted from tier 2's baseline `notice-oneshot-800x480`, below |
| `concepts-notice-no-console-opened.png` | [concepts/heads.md](../concepts/heads.md): vtium's notice that a console the open chord opened did not open, over a shell session | Converted from tier 2's baseline `notice-no-console-opened-800x480`, below |
| `concepts-notice-alone-stopped.png` | [concepts/heads.md](../concepts/heads.md): vtium's notice that a crash loop stopped every head under the closed policy, alone on the boot display | Converted from tier 2's baseline `notice-alone-stopped-800x480`, below |
| `concepts-notice-anti-lockout.png` | [concepts/flows.md](../concepts/flows.md): the anti-lockout guard's notice, over a shell session | Converted from tier 2's baseline `notice-anti-lockout-800x480`, below |
| `concepts-notice-rescue.png` | [concepts/flows.md](../concepts/flows.md): the rescue key's notice while the head `desk` is active, over a shell session | Converted from tier 2's baseline `notice-rescue-800x480`, below |
| `concepts-notice-rescue-no-head.png` | [concepts/flows.md](../concepts/flows.md): the rescue key's notice while no head is active, over a shell session | Converted from tier 2's baseline `notice-rescue-no-head-800x480`, below |
| `concepts-osd-full.png` | [concepts/osd-and-notices.md](../concepts/osd-and-notices.md): vtium's on-screen display under `osd = full` on the active head, over a shell session | Converted from tier 2's baseline `osd-full-800x480`, below |
| `concepts-osd-minimal.png` | [concepts/osd-and-notices.md](../concepts/osd-and-notices.md): vtium's on-screen display under `osd = minimal` on the active head, over a shell session | Converted from tier 2's baseline `osd-minimal-800x480`, below |
| `concepts-panic.png` | [concepts/start-up.md](../concepts/start-up.md): vtium's panic screen for a closed vtium.conf whose errors leave no head, alone on the boot display, with the ASCII drawing of a panicked Tux beside the report | Converted from tier 2's baseline `panic-800x480`, below |
| `howto-save.png` | [change-the-configuration.md](../change-the-configuration.md): Save's review of one change, the size 11 pt added to the look big, with the warning the check reports | Drawn from the TUI baseline `save-100x30`, below |
| `howto-fresh-install.png` | [change-the-configuration.md](../change-the-configuration.md): the Settings tab with Fonts and text open and a value typed for font-name | Drawn from the TUI baseline `settings-typing-100x30`, below |
| `howto-cullet-mono-11.png` | [change-the-configuration.md](../change-the-configuration.md): a look's card with the list box of its font sets open under the Font set line | Drawn from the TUI baseline `looks-card-list-100x30`, below |
| `howto-jetbrains-mono.png` | [change-the-configuration.md](../change-the-configuration.md): the look my-look's card on a fresh machine with the font set jetbrains-mono, whose fonts are not active, and [f] Fix | Drawn from the TUI baseline `fresh-look-fix-100x30`, below |
| `howto-activate-family.png` | [change-the-configuration.md](../change-the-configuration.md): the Fonts tab's tree, Monospace and the family DejaVu Sans Mono open, its style Regular highlighted | Drawn from the TUI baseline `fonts-list-100x30`, below |
| `howto-fix.png` | [change-the-configuration.md](../change-the-configuration.md): the Problems screen with one warning, its whole text and the [f] key that fixes it | Drawn from the TUI baseline `problems-100x30`, below |
| `howto-use-look.png` | [change-the-configuration.md](../change-the-configuration.md): the message row over the Looks tab while vtium's banner asks whether to keep the look that Use tries | Drawn from the TUI baseline `looks-use-100x30`, below |
| `howto-make-a-look.webm`, `howto-make-a-look.png` | [change-the-configuration.md](../change-the-configuration.md): vtium-config on a 1280×800 vtium console making the look big, giving it to the terminal console and saving it, one screen a second, and its poster, the Looks tab before the new look; the recording draws the case's font set mono in Terminus's 16×32 bitmap font, in place of the case's test font, which draws every character as a box, so the video ends on Save's result at 80×25 | Recorded in tier 3's guest from vtium-config's use case `looks/make-a-look-and-use-it-on-the-console`. The target that recorded it, `make demo-video`, left with vtium-config, and [the issue of what its repository still needs](https://github.com/vtium/vtium-config/issues/11) tracks its return |
| `howto-restore-version.png` | [change-the-configuration.md](../change-the-configuration.md): the sheet of a snapshot from History, with [v] View changes and [a] Use this snapshot | Drawn from the TUI baseline `history-version-100x30`, below |
| `scenario-cullet-mono-11.svg` | [change-the-configuration.md](../change-the-configuration.md): a look set to draw Cullet Mono at 11 pt: the keys on the look's card, the `font-name` and `font-size` lines Save writes to vtium.conf with one sudo, and the same lines written by hand and checked with `vtium check-config` | Written by hand, its claims in `scenario-cullet-mono-11.claims.tsv`; `rsvg-convert scenario-cullet-mono-11.svg -o OUT.png` renders it to check |
| `scenario-jetbrains-mono.svg` | [change-the-configuration.md](../change-the-configuration.md): a look's font set changed to jetbrains-mono, whose fonts are not active: the card's marks, the problem, `[f] Fix` activating the fonts that are installed and trusted, and the lines Save writes to vtium.conf and batch.conf | Written by hand, its claims in `scenario-jetbrains-mono.claims.tsv`; `rsvg-convert scenario-jetbrains-mono.svg -o OUT.png` renders it to check |
| `scenario-activate-family.svg` | [change-the-configuration.md](../change-the-configuration.md): Space on a family in the Fonts tree: the tree's levels, each trusted file of the family activated as one change, the fence on the upper levels, and the lines Save writes to batch.conf | Written by hand, its claims in `scenario-activate-family.claims.tsv`; `rsvg-convert scenario-activate-family.svg -o OUT.png` renders it to check |
| `scenario-fix.svg` | [change-the-configuration.md](../change-the-configuration.md): a problem on the Problems screen fixed with `[f] Fix`: the kind's macro played on the open document, the draft's `NAME.batch` lines, Undo and Redo, and the batch.conf lines Save writes | Written by hand, its claims in `scenario-fix.claims.tsv`; `rsvg-convert scenario-fix.svg -o OUT.png` renders it to check |
| `scenario-fresh-install.svg` | [change-the-configuration.md](../change-the-configuration.md): a fresh install with no vtium.conf and no batch.conf: what vtium uses, the draft vtium-config opens, Activate needed fonts leaving no problem, and the two files the first Save writes | Written by hand, its claims in `scenario-fresh-install.claims.tsv`; `rsvg-convert scenario-fresh-install.svg -o OUT.png` renders it to check |
| `scenario-restore-version.svg` | [change-the-configuration.md](../change-the-configuration.md): a snapshot restored from History: the snapshot's sheet, Use this snapshot as one change, Save, Undo after the Save, and where History keeps its files | Written by hand, its claims in `scenario-restore-version.claims.tsv`; `rsvg-convert scenario-restore-version.svg -o OUT.png` renders it to check |

The showcase shows its own figures, `showcase-*.svg`, and borrows figures that other pages already show. `showcase-borrowed.tsv` lists each borrowed figure with its category, the page that shows it and the caption the showcase gives it, and the showcase uses the figure as it is, with no copy.

The screens are tier 2's screens ([tools/tier2](https://github.com/vtium/vtium/blob/main/tools/tier2/README.md)), drawn into memory by vtium-term and vtium-render and converted from PPM with ImageMagick, `-strip` keeping the PNG free of timestamps so a redraw gives the same bytes. From the repository's root:

```sh
cargo build --release -p vtium-tier2 --bins
target/release/tier2 render --out DIR
for n in palette cjk underline; do
  magick DIR/$n-unifont.ppm -strip docs/figures/concepts-screen-$n.png
done
```

The two small-display screens are tier 2's own baselines for #75, reviewed by the operator, converted the same way:

```sh
for s in 320x240 640x480; do
  magick tools/tier2/baselines/small-$s.ppm -strip docs/figures/concepts-screen-small-$s.png
done
```

The four pictures of how tier 2 flags a difference come from a real run of tier 2 with one letter planted in the `small-320x240` screen's bytes. On a copy of `tools/tier2/src/screens/small.rs`, change `notes.txt` to `notas.txt` in the `ls` line of `SMALL_40`, run tier 2, then put the file back. The run fails `small-320x240`, `small-320x240-1bit` and `vitrified-320x240`, and it exits 1. The crop is the fourth row of 8×8 character cells, from column 12 to column 22. From the repository's root:

```sh
cp tools/tier2/src/screens/small.rs small.rs.bak
sed -i 's/  notes.txt  \\x1b\[36mlib/  notas.txt  \\x1b[36mlib/' tools/tier2/src/screens/small.rs
make tier2
mv small.rs.bak tools/tier2/src/screens/small.rs && touch tools/tier2/src/screens/small.rs
O=tools/tier2/out
for p in golden:tools/tier2/baselines/small-320x240.ppm actual:$O/actual/small-320x240.ppm diff:$O/diff/small-320x240.ppm; do
  magick ${p#*:} -crop 88x8+96+24 +repage -filter point -scale 800% -strip docs/figures/concepts-judged-${p%%:*}-crop.png
done
magick $O/diff/small-320x240.ppm -strip docs/figures/concepts-judged-diff.png
```

The four pictures of the Flow view are screen baselines of [vtium-config](https://github.com/vtium/vtium-config), which keeps them in `crates/vtium-config/tests/screens/` of its repository. `make tui-shots` there draws them through vtium's renderer in unifont, as [Reviewing the screens](https://github.com/vtium/vtium-config/blob/main/crates/vtium-config/README.md#reviewing-the-screens) describes. The table `FLOW` in vtium-config's `tests/screens.rs` names the keys that reach each screen. The kiosk and the stations show the files under `docs/heads/`, as they are in the commit of vtium that vtium-config pins. To draw the pictures again, run the first command in a checkout of vtium-config, with the full path of a folder for `DIR`, and the others at the top of this one:

```sh
make tui-shots OUT=DIR
cp DIR/flow-default-120x32.png docs/figures/concepts-flow-default.png
cp DIR/flow-kiosk-admin-120x32.png docs/figures/concepts-flow-kiosk-admin.png
cp DIR/flow-stations-120x32.png docs/figures/concepts-flow-stations.png
cp DIR/flow-shared-vts-120x32.png docs/figures/concepts-flow-two-vts.png
```

The pictures of vtium's notices are tier 2's own baselines. A picture is copied once its baseline is approved, which means that `tools/tier2/unapproved.tsv` does not list it. The pictures of the notices that ADR-1520's rewording changed on 2026-12-16 wait for the maintainer's approval of their baselines. Each baseline is drawn at 800×480 in unifont's 8×16 cells, and converted the same way, at its own size. From the repository's root:

```sh
for n in notice-head-file-two notice-head-file notice-alone-partly notice-no-keyboard notice-oneshot notice-no-console-opened notice-alone-stopped notice-anti-lockout notice-rescue notice-rescue-no-head; do
  magick tools/tier2/baselines/$n-800x480.ppm -strip docs/figures/concepts-$n.png
done
magick tools/tier2/baselines/panic-800x480.ppm -strip docs/figures/concepts-panic.png
```

The two pictures of the on-screen display are tier 2's own baselines too, approved and drawn the same way, converted from the repository's root:

```sh
for n in osd-full osd-minimal; do
  magick tools/tier2/baselines/$n-800x480.ppm -strip docs/figures/concepts-$n.png
done
```

The pictures of the how-to guide "Change vtium's configuration" are vtium-config's screen baselines too, drawn in the same two steps. One of them, `fresh-look-fix`, exists for the guide. The guide's steps are macros in [vtium-config's `docs/scenarios/`](https://github.com/vtium/vtium-config/tree/main/docs/scenarios), and a test there plays them.

```sh
make tui-shots OUT=DIR
for p in save:save fresh-install:settings-typing cullet-mono-11:looks-card-list jetbrains-mono:fresh-look-fix activate-family:fonts-list fix:problems use-look:looks-use restore-version:history-version; do
  cp DIR/${p#*:}-100x30.png docs/figures/howto-${p%%:*}.png
done
```
| `looks-crt-afterglow-btop.png` | [looks.md](../looks.md): btop on a 1920×1080 console under the `crt-afterglow` preset, on the GPU path of an Intel UHD 630 laptop, 2026-12-02 | Captured from the running console over ssh with ffmpeg's KMS grabber, detiled through VAAPI: `sudo ffmpeg -device /dev/dri/card1 -f kmsgrab -i - -frames:v 1 -vf "hwmap=derive_device=vaapi,scale_vaapi=format=nv12,hwdownload,format=nv12" shot.png`. NV12 halves the color resolution, so thin colored details are softer than on the screen. The capture shows no mouse arrow: the console it was taken from drew the arrow on the display's cursor plane, which the grabber does not read. |

## The welcome on About VTium

The screenshot comes from vtium 0.1.0-alpha.17 on a 1920×1080 Linux console. A temporary look uses Noto Sans Mono at 18 points and 112 DPI with the arabic, hebrew, indic, cjk-sc, and unifont layers. The cells measure 16×36 pixels. The Earth is NASA's Apollo 17 photograph from `tools/tier3/showcase-photos/whole-earth.png`.

Run the [demo welcome script](https://github.com/vtium/vtium-demo/blob/4bc336ec0541379f53a1837b67b8a2509d564fb4/guest/usr/lib/vtium-demo/welcome) from the root of the vtium checkout. Use a script for the commands below so the shell prints only the final prompt. The first 27 lines of output include the title, space for the picture, and the greetings. The next command places the prompt below them.

```sh
bash /path/to/welcome tools/tier3/showcase-photos/whole-earth.png /dev/null | head -n 27
printf '\033[17;3H\033[?12l\033[2 q'
cd ~
PS1='\W \$ ' bash --noprofile --norc -i
```

Start that shell in your home directory so its prompt shows `~`. Capture the top left 1024×648 pixels of the HDMI signal at native size with the cursor visible. Exit the shell when you finish.
