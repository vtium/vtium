# Keys

These shortcuts control vtium itself. For the configuration tool, see [vtium-config screens and keys](https://github.com/vtium/vtium-config/blob/main/docs/reference/vtium-config-keys.md). Sessions start with `TERM=xterm-vtium`. Before connecting to another host over SSH, check [remote terminfo support](install.md#arch-linux).

A **display group** shows one terminal on one or more displays. Each group can have several **consoles**, each with its own login, screen, and scrollback.

| Keys | What vtium does | Key binding |
|---|---|---|
| Ctrl+Alt+F1 through F12 | Switch Linux virtual terminals (VTs), subject to the device policy. | Fixed |
| Shift+Up, Shift+Down | Scroll one line. | `key-scroll-up`, `key-scroll-down` |
| Shift+PageUp, Shift+PageDown | Scroll one page. | `key-page-up`, `key-page-down` |
| Ctrl+Shift+Up, Ctrl+Shift+Down | Jump to the previous or next prompt if the shell marks prompts with OSC 133. | `key-prompt-up`, `key-prompt-down` |
| Ctrl+= or Ctrl+plus, Ctrl+- | Zoom in or out. | `key-zoom-in`, `key-zoom-out` |
| Super+= or Super+plus, Super+- | Rotate the display group 90° clockwise or counterclockwise. | `key-rotate-cw`, `key-rotate-ccw` |
| Ctrl+Shift+Delete | Reset the visible console and clear its scrollback. | `key-reset` |
| Shift+Insert or middle mouse button | Paste the selection. | `key-paste` for the keyboard |
| Ctrl+click on a link | Copy the link address. | Fixed |
| Ctrl+Shift+O | Show keyboard labels for links. Type a label to copy the address. | `key-link-hints` |
| Ctrl+Super+Right, Ctrl+Super+Left | Show the next or previous console in this group. | `key-console-next`, `key-console-previous` |
| Ctrl+Super+Return | Open a console in this group. | `key-console-open` |
| Ctrl+Super+Backspace | Close the visible console unless it's the last in the group. | `key-console-close` |
| Ctrl+Super+Up, Ctrl+Super+Down | On a roaming keyboard, activate the next or previous group. | `key-focus-next`, `key-focus-previous` |

Full-screen applications can use an alternate screen. While it's active, vtium passes scroll and prompt shortcuts to the application. For example, an editor can use Shift+Up to extend a selection.

If an application exits and even Enter stops working, press Ctrl+Shift+Delete. This clears the visible console, including its scrollback, and resets the terminal modes. Other consoles keep their contents.

### Links and the clipboard

Keyboard [link hints](https://github.com/vtium/vtium/issues/106) work on links marked with OSC 8. Press Escape or Ctrl+Shift+O again to cancel. Copying a link never opens it.

Selecting text with the mouse replaces the current selection. The console keeps its own clipboard, separate from your desktop's. Programs can write it using OSC 52 unless you disable `clipboard-write`. They cannot read it back.

### Which keyboard controls which screen?

A dedicated keyboard controls its assigned group. A roaming keyboard follows the active group. By default, a filled dot briefly marks the new active group when you switch. See [Status and notices](concepts/osd-and-notices.md).

An isolated group's keyboards cannot switch VTs. Under the closed policy, Ctrl+Super+Return and Ctrl+Super+Backspace have no effect. The group keeps the consoles it started with. See [Device policy and isolation](head-file.md#which-input-can-reach-whose-session).

Power actions have no default shortcuts. See [Configuration keys](config.md) and [Power management](systemd.md) before binding `key-reboot`, `key-power-off`, or `key-suspend`.

## Changing the key bindings

Edit `vtium.conf` directly, open **Settings** in `vtium config tui`, or use `vtium config set`. In vtium-config, an empty value removes the shortcut. Use `default` to restore it. See [Change vtium's configuration](change-the-configuration.md).

Write modifiers in angle brackets, followed by the XKB key name. For example, `<Logo>` means Super, `Prior` means Page Up, and `equal` means the equals key. With Shift, write the resulting character, as in `<Ctrl><Shift>V`. Separate alternatives with commas.

The following settings move reset to Ctrl+Alt+R, add Alt+K and Alt+J for scrolling, and let applications handle the zoom-in keys.

```
key-reset = <Ctrl><Alt>r
key-scroll-up = <Shift>Up,<Alt>k
key-scroll-down = <Shift>Down,<Alt>j
key-zoom-in =
```

A new binding replaces all previous combinations for that action. Keep the original combination in the list if you want both shortcuts.

Run `vtium check-config` to find invalid combinations, duplicate bindings, and attempts to bind the reserved VT shortcuts. The report includes the filename and line number.

Older files may use `grab-paste`, `grab-reboot`, `grab-power-off`, or `grab-suspend`. Replace `grab-` with `key-`. The checker reports the old names as notes. vtium-config comments out the old line when you change a binding. If both names occur, vtium uses the current one.

If two bindings share a combination, the first match wins. vtium checks power actions first, followed by console and group controls, then paste. It checks the remaining actions in table order. See [Key binding defaults](config.md#key-bindings).

See [Device shortcuts and recovery](head-file.md#terms) for the rescue key and the effect of isolation.
