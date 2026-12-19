# Fonts, generated at run time

This page describes how vtium gets the glyphs it renders. A glyph is the image of one character in a font. These parts are all built: the font helper, the console's glyph store, the built-in font, switching, preview, and new-frit.

The console does not read font files itself. Two parts do that work for it:

- A **frit**, or font set file, names a font's sources.
- The **font helper** is the program `vtium-font-helper`, which runs in a sandbox. It reads the frit's sources and rasterises them, which means it turns each character into a bitmap. It sends the console those glyphs at the size of the console's character cell, the box on the screen that holds one character. The glyphs come ready to draw, with their map from Unicode characters to glyphs and their metrics, the measurements that place each glyph in the cell.

The console checks each answer from the font helper. It keeps the glyphs in its own memory, and draws them. Nothing is rendered ahead of time. vtium writes no glyph to disk, so the glyphs are gone when vtium stops.

The font terms come from glassmaking. [why-vtium.md](../why-vtium.md) explains why, for a newcomer.

The figure below follows a font from the moment you choose it to the screen. Each command in the figure is a vtium config command, and the color of each box says which user that part runs as.

![How a font reaches the console. On the left, you work in vtium-config. The Fonts tab lists the fonts as a tree, from Outline to a class, a family and its styles. Space activates a whole family or one style, and Activate needed fonts activates the fonts your looks use that are installed but not active. In the Looks tab, New font set makes a font set whose text font brings its family's Bold and Italic, and a look's Font set line names it. Save, with Ctrl+S, installs it all with one sudo. In the middle, root owns /etc/vtium. batch.conf lists the fonts you activated, one path a line. The frit, fonts/NAME.vtfrit, names each style's source file. vtium.conf's look names the frit. On the right, a package owns its list in /usr/share/vtium/batch.d, which names the fonts its font sets use, and the font files themselves. A font file is active while a list or batch.conf names it. vtium, the console, runs as root. It reads vtium.conf at start, and the batch again at each new login. It reads the look's frit and the batch once each passes the ownership check. It holds the built-in font, vtium-builtin, which draws the first frame and each character the store lacks, else a hollow box, and the glyph store in its memory. It sends the frit and the characters to the font helper, vtium-font-helper, which runs as nobody in a sandbox. The helper opens only the active font files and sends back glyphs, which vtium checks. In your session, vtium config look use NAME asks vtium with OSC 50 to try a look. k in vtium's banner keeps the look's font set until the session ends.](../figures/concepts-fonts-path.svg)

## Try many, keep one

Someone choosing a font tries many and keeps one. `vtium config preview` renders a sample of each font it names, the way the font helper would render it. It uses the size that its `--size` option gives. Without `--size`, it uses the font size in vtium.conf. In a terminal that shows kitty graphics images, it shows the sample as an image. In other terminals, it prints a line of text for each font. It writes nothing.

## The frit

A font is declared in a **frit**. The name comes from glassmaking, where frit is the ground glass that a glassmaker melts again. A frit is a small text file, `/etc/vtium/fonts/NAME.vtfrit`. It names the font's sources in order, and a later source fills in only the characters that the earlier sources do not have. The frit also names the character cell the font is drawn in.

A frit's sources can be any of these:

- console fonts
- font files
- the kernel's own font
- outline fonts, color emoji among them, which the font helper finds among the fonts installed on the machine by their family name

There are three ways to write a frit, and all three give the same file:

- You can write it by hand.
- `vtium config new-frit FONT...` makes a frit of the fonts you name, in the order you name them. `vtium config new-frit` with no fonts, run at a terminal, opens vtium config's full-screen tool at the Looks tab's form for a new font set.
- `vtium config new-frit --template` prints a frit with each key explained. `vtium config new-frit --from FILE` adds the frit you wrote from that template to your draft, and `vtium config install` installs it. This way, a script or a package can make a frit without answering questions.

Installing a frit asks for sudo once. On the command line, `vtium config install` installs the frits of your draft with vtium.conf. In `vtium config tui`, Save shows a review of the font sets it changes before it asks for sudo. See [Change vtium's configuration](../change-the-configuration.md) for both, and for a frit you write by hand.

vtium reads a frit only when it passes the same ownership check as vtium.conf. Root must own the frit, and no other user may be able to change it or any folder above it. When a frit fails that check, vtium does not read it. vtium logs the file and the reason, and renders the text in bitmap Terminus, or in the built-in font where Terminus cannot draw. See [The built-in looks and the fallback](#the-built-in-looks-and-the-fallback) for details. `vtium check-config` reports the same refusal.

`vtium-config --help about` draws the tool's name in glass. See [the glass banner issue](https://github.com/vtium/vtium/issues/112).

You do not need a frit for every font. When `font-name` names an installed font's family instead of a frit, vtium makes a frit for that font on the fly. The Fonts tab of `vtium config tui` lists the fonts installed on the machine as a tree: bitmap or outline, then the class, such as Monospace, then the family, then each style. Space activates a whole family or one style. With the whole family active, a font set draws the family's real bold and italic styles.

## The catalog of font sets

vtium ships a catalog of font sets, each named after the font it is based on. You can name any of them in vtium.conf or choose one with `vtium config`. The sets come in six categories:

| Category | What its sets are for | Examples |
|---|---|---|
| Console fonts | The bitmap fonts of the Linux console: kbd's, Terminus, and the Linux kernel's own | `terminus`, `default8x16`, `linux-vga-8x16` |
| Classic hardware fonts | The look of a historic terminal or workstation | `ibm-vga`, `sun-gallant`, `dec-vt220`, `dec-vt420` |
| Code-friendly fonts | Outline fonts designed for code | `jetbrains-mono`, `fira-code`, `hack` |
| Nerd Fonts | Code fonts in their Nerd Fonts build, with the icons inside the font | `jetbrains-mono-nerd`, `caskaydia-cove` |
| Scripts and regions | A writing system beside Latin text | `noto-arabic`, `noto-cjk-jp` |
| Small panels | Cells from 6×9 to 8×16 on the smallest build | `unifont-icons`, `unscii-icons`, `tiny5` |

Each set is ready to use. Its own font draws the text, and shared parts called layers add the rest: Nerd Fonts' icons, color emoji, and GNU Unifont for every other character. vtium draws box drawing, blocks and Braille itself. A layer is a file in `/etc/vtium/fonts/layers/`, and a set adds it with a `layer=` line. You can build your own set from the same layers. See [Layers that frits share](../fonts.md#layers-that-frits-share).

vtium ships the sets, not the fonts. Each set names every font it needs, with its version and its web page. The `vtium-fonts` package installs a list in `/usr/share/vtium/batch.d` that activates every font file its sets name. So a font becomes active as soon as its own package is installed. See [The list of active resources](resources.md#the-list-of-active-resources). If the text font is missing, vtium tries the next font in the look's chain. For example, without VT420, the `dec-vt420` set uses Terminus for text if available, then the built-in font. The layers still supply extra characters. `vtium config fonts` names each missing font and where to get it. See [Install a missing font](../fonts.md#install-a-missing-font).

The Linux kernel's own console fonts are under the GPL, so vtium ships none of them. Each set named `linux-` uses a console font file from kbd or Terminus whose glyphs match the kernel's font. For example, `linux-ter-16x32` uses Terminus's `ter-i32b`, which holds the same glyphs as the kernel's Terminus 16×32.

### Nerd Fonts icons and the Font Logos

No vtium package carries a Nerd Fonts file. Every Nerd Fonts build includes the Font Logos icons, such as the Arch Linux logo in a shell prompt. Nerd Fonts lists those icons with no license grant. To get the logos and every other Nerd Fonts icon, install your distribution's Nerd Fonts package. For example, Arch's `ttf-nerd-fonts-symbols-mono` installs Symbols Nerd Font Mono. Each set that adds the `nerd-symbols` layer then draws every Nerd Fonts icon from that font, the logos included. A set in the Nerd Fonts category draws them from its own font once you install that build. Until then, each icon draws as a hollow box. See [the font catalog issue](https://github.com/vtium/vtium/issues/413).

## Drawing at run time

When vtium starts, it draws the first frame at once in the built-in font, in the character cell that the frit states. The frit's glyphs then replace the built-in ones, character by character, as the font helper sends them. The font helper sends the characters on the screen first. While the console asks for nothing else, it goes on to printable Latin characters and box-drawing characters. After those, it sends the rest of the characters the frit covers.

The glyphs live in a store in vtium's memory. The store's limit depends on how much memory the machine has. When the store reaches its limit, the font helper stops filling it. Only a request for characters on the screen makes room in a full store. It evicts the glyphs least recently shown first.

The font helper starts the first time the console needs it, and exits when it has nothing to do. When one font makes the font helper crash or hang, vtium starts the helper again without that font, and the font set's other fonts go on drawing. vtium leaves that font out until vtium restarts. A boot gives the helper three chances to recover, and after that the built-in fonts draw the whole font set.

## The built-in looks and the fallback

A look is what a terminal renders with: its font set, size, color scheme and vtlook. vtium compiles three looks into its binary: `default`, `vt-console` and `builtin`. Each names its fonts by the paths where vtium's packages install them, and reads no frit or layer file. So each one loads with the vtium binary alone, where it renders everything in the built-in font.

A built-in look's text fonts form a chain, a list that vtium tries in order. vtium renders the text in the first font whose files are installed and active, and whose cell meets that font's `min-cell`, the smallest cell it may render in. The built-in font ends every chain and fits any cell. The look's layers fill in behind whichever font renders the text.

- `default`: Cullet Mono, with a `min-cell` of 8×16, then bitmap Terminus, then the built-in font. Behind them come Cullet Mono's icons, Symbols Nerd Font Mono, Noto Color Emoji and GNU Unifont.
- `vt-console`: bitmap Terminus, then the built-in font, with Unifont behind them.
- `builtin`: the built-in font alone.

Cullet Mono needs an 8×16 cell because Unifont's narrow glyphs are 8 pixels wide and 16 high. Unifont is the one font for Chinese, Japanese and Korean that every vtium package installs. Cullet Mono's cell reaches 8×16 at 18 pixels, so `default` renders Terminus below that, as on a 640×480 display. Under 16 pixels no installed font draws Han, kana or Hangul, so every look shows them as hollow boxes. The minspec build puts Terminus first in `default`'s chain.

vtium judges the chain again at start, at each zoom, when a display joins the head, and when the font helper reports an outline font's cell. A miss changes only the font, and the look keeps its colors and vtlook. So a zoom to 18 pixels brings Cullet Mono back, and vtium logs one line each time a font misses its `min-cell`.

A head with no look, or whose look has no `[look NAME]` section, renders `default`. `default` names no font of its own, so the `font-name` at the top of vtium.conf wins over its chain. `vt-console` and `builtin` name their fonts, so they win over the top level's `font-name`, as any look that names a font does. A section named after a built-in look adjusts that look and never replaces it.

A font that you choose falls back to the end of `default`'s chain. This holds for the font that `font-name` names at the top level or in a look of your own. Where that font is missing, cannot be read, or misses its look's `min-cell`, vtium renders the text in bitmap Terminus, else in the built-in font. The font set's own layers stay behind the fallback, with Unifont after them. vtium does not read the console font that vconsole.conf names. When the font helper is not available, the console renders the built-in font and logs why.

The built-in font, `vtium-builtin`, is the only font compiled into vtium. It holds printable ASCII, Latin-1, box drawing, blocks, and IBM code page 437, in strikes of 8×8, 8×16 and 16×32. It draws each of those characters that a frit does not have. Every other character that no font holds draws as a hollow box as wide as its cells. GNU Unifont is an installed font, the `unifont` layer, which ends each of vtium's font sets. vtium's own messages, such as its notices, use the built-in font too. See [The font of vtium's messages](osd-and-notices.md#the-font-of-vtiums-messages) for details.

## Switching

vtium-config's `look use` command uses a look on the running console, and so the look's frit, as `u` does in the Looks tab. It asks through the terminal with a trial form of xterm's font control sequence, OSC 50. vtium then shows its banner, and a key in the banner keeps the look or puts the console back.

A program can also switch the console to another frit or to the built-in font with OSC 50's plain form. vtium acts on that form while its allow-font-ops setting is on, as it is by default.

A kept look or a switch lasts until the session it came from ends. The session ends when its program exits, when its console closes, or when vtium hangs it up. vtium then returns the console to the font the configuration gives.
