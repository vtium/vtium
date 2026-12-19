# Links, clipboards, and tmux

## Copy a link or paste text

You can copy a hyperlink's address and paste it into a browser. vtium never opens the address automatically.

A program can copy text to the terminal's clipboard with OSC 52. For example, an editor running over SSH can copy a selection for you to paste locally. Programs cannot read the clipboard back through OSC 52. You decide when to paste.

## Work in several panes

Run `tmux` if you want to see two shells side by side. Each vtium display group shows one console at a time. A multiplexer such as tmux divides that console into panes and lets you switch between windows.

## Transfer files and manage windows

Use `scp` or `rsync` to transfer files. vtium fills the virtual terminal, so there is no desktop window to move, resize, or title. It provides neither desktop notifications nor a remote control interface.

See [What vtium does not do](../concepts/what-vtium-does-not-do.md) for the design choices behind these limits.
