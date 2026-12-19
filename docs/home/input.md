# Keyboard and mouse input

vtium uses the keyboard layout configured for your Linux console. You can select text with the mouse, paste with the middle button or Shift+Insert, and scroll with Shift+PageUp or Shift+PageDown.

![A console screen in a smooth monospaced font: a heading, a list of four web addresses, and a line that names the ten pointer shapes vtium draws. The mouse pointer, a white hand with a raised finger and a dark outline, points at the second address, which has a dashed underline while the pointer is over it.](../showcase/pointer.png)

Use **Flow** to assign a keyboard or mouse to a display group. A roaming keyboard follows the active terminal. vtium reads input from Linux through evdev and uses libxkbcommon to translate key presses. See [Keyboard and pointer examples](../showcase/input-and-pointer.md).

## What programs get

Programs can use xterm key encodings or the [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/). With the kitty protocol, an editor can distinguish modifier combinations and detect when you release a key. vtium supports SGR, urxvt, and pixel mouse reports, focus changes, and bracketed paste. See [Keyboard shortcuts](../keys.md) for the keys vtium handles itself.

Displaying text and entering it are separate capabilities. vtium can display Chinese, Japanese, and Korean text, but it lacks a built-in [input method](https://github.com/vtium/vtium/issues/45) for composing it. [Braille displays](https://github.com/vtium/vtium/issues/46) are also unsupported.

## Keys that act on the machine

By default, vtium binds no keys to reboot, power off, or suspend. To add shortcuts, set `key-reboot`, `key-power-off`, or `key-suspend` in `vtium.conf`.

Check `/proc/sys/kernel/ctrl-alt-del` before binding a reboot key. A value of 0 requests a clean shutdown through init. Any other value causes an immediate kernel restart, which can lose unsaved work. The power-off key asks init to stop services and unmount filesystems. See [Input](../features.md#input).
