# The pointer file

Set `pointer-theme` in `vtium.conf` to an SVG file or a desktop cursor theme directory. You can set a default for all displays or override it in a `[look NAME]` section. Choose one of these examples.

```
pointer-theme = /etc/vtium/my-pointers.svg
pointer-theme = /usr/share/icons/Adwaita
```

Use an absolute path. For a desktop theme, name the directory that contains `cursors`. vtium doesn't search other icon directories or follow `Inherits=` entries.

Until the theme loads, vtium uses its built-in pointers. It also uses them for missing shapes. If you set `pointer-char`, that character replaces the default arrow. The theme still supplies the other shapes.

## The ten shapes

Applications can request a pointer shape with OSC 22. Use these names in your SVG file.

| Name | What it shows |
|---|---|
| `default` | The arrow |
| `text` | An I-beam, over text |
| `pointer` | A hand, over a link |
| `crosshair` | A thin cross, for picking a point |
| `wait` | An hourglass, while a program is busy |
| `progress` | The arrow with a small hourglass, while a program is busy but still takes input |
| `not-allowed` | A circle with a slash |
| `move` | Four arrows |
| `ew-resize` | A double arrow pointing left and right |
| `ns-resize` | A double arrow pointing up and down |

## An SVG pointer file

Start with a copy of `/usr/share/vtium/pointers.svg`. Change the symbols in an SVG editor, then [activate your copy](#who-reads-the-file) and set `pointer-theme` to its path.

Define each shape as a `<symbol>` with a unique `id`. The symbol can appear anywhere in the file. It needs three attributes.

- `id` is the shape's name from the table above.
- `viewBox` sets the symbol's coordinates and its proportions.
- `data-hotspot="x y"` is the point the pointer names, such as the arrow's tip. It uses the viewBox's coordinates and must lie inside the viewBox.

```xml
<svg xmlns="http://www.w3.org/2000/svg">
  <symbol id="default" viewBox="0 0 11 18" data-hotspot="0 0">
    <polygon points="0,0 0,16 4,12 7,18 9,17 6,11 11,11" fill="#fff" stroke="#000"/>
  </symbol>
</svg>
```

A symbol can use anything else the file defines, such as a gradient in its `<defs>` or a style sheet. Nothing outside the symbols is drawn.

The pointer is one character cell tall, within a range of 8 to 64 pixels. vtium preserves the `viewBox` proportions and scales down pointers wider than 64 pixels. The hotspot determines which pixel receives a click. Zooming adjusts the pointer to the new cell height. vtium caches the 16 most recent heights.

Edges are smooth by default. For pixel art, add `shape-rendering="crispEdges"` to the `<svg>` element. This fills pixels whose centers fall inside a shape.

The file size limit is 1 MiB. Convert text to paths before saving. vtium skips text, fonts, and embedded images. If a symbol has no visible artwork left, vtium uses the built-in shape.

## A cursor theme

A theme such as `/usr/share/icons/Adwaita` stores its cursor files in a `cursors` subdirectory. For each shape, vtium tries the filenames below in order and uses the first one it can render.

| Shape | Files vtium tries |
|---|---|
| `default` | `default`, `left_ptr` |
| `text` | `text`, `xterm` |
| `pointer` | `pointer`, `hand2` |
| `crosshair` | `crosshair`, `cross` |
| `wait` | `wait`, `watch` |
| `progress` | `progress`, `left_ptr_watch` |
| `not-allowed` | `not-allowed`, `crossed_circle` |
| `move` | `all-scroll`, `fleur` |
| `ew-resize` | `ew-resize`, `sb_h_double_arrow`, `col-resize` |
| `ns-resize` | `ns-resize`, `sb_v_double_arrow`, `row-resize` |

A cursor file can contain several sizes. vtium picks the closest match to the character cell height. To use the same size as your desktop, set `pointer-size` in pixels.

```
pointer-size = 24
```

vtium uses the original colors and dimensions, up to 64 pixels per side. It keeps up to four 64×64 images per shape. Animated cursors show only the first frame.

A cursor file may be at most 16 MiB, with at most 4,096 entries in its table of contents.

## Who reads the file

In **Looks**, select the pointer theme and press Space to activate it in your draft. Save the draft to install the change. If you edit `/etc/vtium/batch.conf` manually, list the theme directory or the SVG file itself. A fresh installation already includes `/usr/share/vtium/pointers.svg`.

Root must own the resource and its parent directories. Neither the group nor other users may write to them. Symbolic links inside a theme must stay within the theme directory. vtium rereads [active resources](../fonts.md#active-fonts) when a session ends, so activation changes apply at the next login.

The sandboxed font helper renders the shapes. vtium checks each image before displaying it.

## What vtium logs

For each affected shape, vtium logs the problem and falls back to its built-in pointer.

- A path that is neither an SVG file nor a folder with a `cursors` folder: "vtium draws its own pointer pictures. The pointer file /usr/share/icons/default is not an SVG file, and not a folder that holds a cursors folder."
- A file vtium does not read, because it is too long or others can change it. The line names the file, and for an ownership problem the command that fixes it.
- A picture the font helper cannot draw: "vtium draws its own picture for the wait shape. The font helper cannot draw that shape from /home/kim/pointers.svg, because its symbol has no data-hotspot."
- A picture that fails vtium's checks: "vtium draws its own picture for the wait shape. vtium does not use the picture from /home/kim/pointers.svg, because the font helper sent a picture in which no pixel shows."
- A font helper that fails or stops answering while it draws the file. vtium keeps the pictures it has, asks for no more, and logs the reason in the line.
- Shapes the file lacks, at info level: "vtium draws its own pictures for the ew-resize and ns-resize shapes, because the pointer file /usr/share/icons/Oxygen_White has no picture for them."

`vtium check-config` checks the `pointer-theme` of the top level and of each look. It reports a path that names neither an SVG file nor a folder that holds a `cursors` folder, on that path's own line. It also says when the list of active resources does not list the theme, because vtium then draws its own pictures. It does not check the pictures in the file, because the console reads them through the font helper where it runs.

See [Configuration keys](../config.md) for `pointer-theme`, `pointer-size` and `pointer-char`.
