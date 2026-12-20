# How vtium renders fonts

A look selects a **font set**. The set assigns fonts to roles, so the regular text, bold text, emoji, and symbols in one line can come from different files. The [font helper](../home/security-and-system.md#helpers-in-a-sandbox) reads active fonts in a sandbox and renders glyphs, the shapes that appear on screen. The console checks each result and keeps the glyphs in memory.

## Try many, keep one

Open **Fonts** in `vtium config tui` to compare fonts by family, writing system, or both. Use the preview to check a sample, then press Space to activate a font or family in your draft. Hiding a font only changes what the lists show. It stays available to the sets that use it.

In **Looks**, edit a font set and choose the regular face, styles, and additional fonts. You can combine a bitmap font for code with outline fonts for scripts and symbols. See [Choose a font](../fonts.md).

From a shell, `vtium config preview` renders a sample for each font you specify. Use `--size` to override the configured size. Terminals that support kitty graphics display the samples as images. Other terminals show text instead. A preview leaves the configuration unchanged.

![An outline font in the Latin group supplies four faces. Saving installs the font set and the look that uses it. The helper renders active fonts for the console.](../figures/concepts-fonts-path.svg)

## The frit

A *frit* is a font set file. You will see this [glassmaking term](../why-vtium.md#why-glass) in filenames and commands. An installed set lives in `/etc/vtium/fonts/NAME.vtfrit`. It lists font sources, their roles, and optional settings such as the character cell size. It contains no font data.

- Run `vtium config new-frit FONT...` to create a set from the fonts in the order you specify. Without arguments, the command opens the form in **Looks**.
- To edit a file by hand, start with `vtium config new-frit --template`. Use `vtium config new-frit --from FILE` to add the result to your draft.
- Review and save in the editor, or run `vtium config install`. Installation requires administrator access. See [Change the configuration](../change-the-configuration.md).

The system service reads only sets owned by root. Other users must have no write access to the file or its parent directories. Both the console log and `vtium check-config` explain any refusal. When `font-name` names a family directly, vtium creates a temporary set for it.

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

Some catalog entries refer to fonts packaged separately. Run `vtium config fonts` to see which fonts are missing and where to get them. The `vtium-fonts` package provides [activation lists](resources.md#the-list-of-active-resources) under `/usr/share/vtium/batch.d`. Listed files become active when you install their packages.

If the text font is missing, vtium tries the next font in the look's chain. For example, without VT420, the `dec-vt420` set uses Terminus for text if available, then the built-in font. The layers still supply extra characters. See [Install a missing font](../fonts.md#install-a-missing-font).

The Linux kernel's own console fonts are under the GPL, so vtium ships none of them. Each set named `linux-` uses a console font file from kbd or Terminus whose glyphs match the kernel's font. For example, `linux-ter-16x32` uses Terminus's `ter-i32b`, which holds the same glyphs as the kernel's Terminus 16×32.

### Nerd Fonts icons and the Font Logos

No vtium package carries a Nerd Fonts file. Every Nerd Fonts build includes the Font Logos icons, such as the Arch Linux logo in a shell prompt. Nerd Fonts lists those icons with no license grant. To get the logos and every other Nerd Fonts icon, install your distribution's Nerd Fonts package. For example, Arch's `ttf-nerd-fonts-symbols-mono` installs Symbols Nerd Font Mono. Each set that adds the `nerd-symbols` layer then draws every Nerd Fonts icon from that font, the logos included. A set in the Nerd Fonts category draws them from its own font once you install that build. Until then, each icon draws as a hollow box. See [the font catalog issue](https://github.com/vtium/vtium/issues/413).

## Drawing at run time

The built-in font renders the first frame while the helper prepares the selected fonts. The helper prioritizes visible text. As characters arrive, the console replaces the temporary glyphs. If the cache fills, a request for visible text can evict the least recently displayed glyphs. Restarting vtium clears the cache.

If a font crashes or stalls the helper, vtium can restart it without that font. After repeated failures, the built-in font keeps the console readable.

## The built-in looks and the fallback

A missing text font and a missing character have different effects. If the text font cannot supply a usable cell, vtium tries the next font in the chain. If a single character is missing, other fonts in the set can supply it without changing the grid.

The standard packages include three built-in looks.

- `default`: Cullet Mono, with a `min-cell` of 8×16, then bitmap Terminus, then the built-in font. Behind them come Cullet Mono's icons, Symbols Nerd Font Mono, Noto Color Emoji and GNU Unifont.
- `vt-console`: bitmap Terminus, then the built-in font, with Unifont behind them.
- `builtin`: the built-in font alone.

The minimum cell size for Cullet Mono leaves room for Unifont's narrow glyphs. Zooming in can bring Cullet Mono back once it fits. Changing the text font this way keeps the look's colors and effects.

A display group without a look uses `default`. A top-level `font-name` overrides the first choice in `default`. The other two built-in looks specify their own fonts. For a font you choose, vtium falls back to Terminus and then the built-in font. If the helper cannot start, only the built-in font is available.

The built-in font, `vtium-builtin`, includes printable ASCII, Latin-1, box drawing, blocks, and IBM code page 437. Its sizes are 8×8, 8×16, and 16×32. If no font has a character, you see a hollow box. [Console notices](osd-and-notices.md#the-font-of-vtiums-messages) also use the built-in font.

## Switching

On a vtium console, press `u` in **Looks** or run `vtium config look use NAME`. Press `k` in the banner to keep the look for this session. If the result is unreadable, wait ten seconds for the previous look to return. Save the configuration to use your choices at future logins.

Applications can request a font switch through OSC 50 when `allow-font-ops` is enabled. The switch lasts until the session that requested it ends.
