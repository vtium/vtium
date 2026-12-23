# Managing VTium

If you're trying vtium for the first time, [run it on one virtual terminal](tutorial-try-vtium.md). You can keep your desktop on another VT and switch between them with Ctrl+Alt and a function key.

## Set up a console

- [Install alongside an Arch desktop](express-setup.md) or [install from a checkout](install.md).
- [Choose which VTs run vtium](install.md), including how to share a machine with `kmscon`.
- [Recover a console you can't read](get-a-usable-console-back.md) from another VT or over SSH.

## Change the display

Run `vtium config tui` as yourself. The **Flow** tab opens first. Pick a display group to see which look it uses.

![Flow shows one console mirrored on all displays. The keyboard follows the active terminal.](figures/concepts-flow-default.png)

| Goal | Where to start |
|---|---|
| Make text larger | [Change the size in Looks](change-the-configuration.md#cullet-mono-at-11-pt) |
| Use a font from your home folder | [Activate a family](change-the-configuration.md#activate-a-font-family) |
| Combine a bitmap font with icons or emoji | [Build your first font set](tutorial-first-frit.md) |
| Check language support | [Find fonts by writing system](fonts-for-scripts.md) |
| Try different colors or filters | [Color schemes](palettes.md), [effect files](looks.md), and [Ghostty shaders](ghostty-shaders.md) |
| Give each monitor a keyboard | [Set up display groups](heads.md) |
| Run a kiosk | [Assign one screen and keyboard to an application](heads.md#a-kiosk) |

## Review and apply changes

Press Ctrl+S to review the draft. Press Ctrl+S again to install the changes, or Esc to keep editing. You can also [use the command line](configure.md#the-commands) or [edit the file directly](configure.md#the-file).

- [Try a look on the console](change-the-configuration.md#use-a-look-on-the-console) before you save.
- [Check which fonts and other files vtium can use](install.md#choosing-what-vtium-may-use).
- [Restore a snapshot](change-the-configuration.md#restore-a-snapshot) or [diagnose a problem](troubleshooting.md).

## See also

[Keyboard shortcuts](keys.md) · [Configuration settings](config.md) · [System services](systemd.md) · [How vtium works](concepts/index.md) · [Arch packages](https://github.com/vtium/vtium-arch) · [Report an issue](https://github.com/vtium/vtium/issues)
