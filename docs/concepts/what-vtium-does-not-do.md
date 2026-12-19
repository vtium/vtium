# What VTium does not do

A terminal interprets output from local applications, remote shells, and even files you print. vtium limits what those bytes can do on your machine.

- **Links.** Ctrl+click copies a link's address. You decide where to paste it. Printing a link cannot launch a browser.
- **Clipboard.** Programs can copy text to the clipboard with OSC 52. vtium ignores requests to read it back because the reply could reach another program.
- **Window titles.** A VT has no title bar. vtium ignores title changes and replies to title queries with a fixed empty title. Otherwise, a program could set the title and receive that text back as keyboard input.
- **Window size.** A VT fills the screen. Requests to move, raise, minimize, or maximize a window have no effect. With [`allow-window-ops`](../config.md) enabled, vtium can adjust the font size to fit a requested number of rows and columns.
- **Tabs and panes.** A [display group](heads.md) shows one console at a time. Run a terminal multiplexer such as tmux to see several panes at once.
- **Desktop services.** vtium ignores notification sequences (OSC 9, 777, and 99) and progress reports (OSC 9;4). It refuses kitty file transfers and remote control requests. For file transfers, use a program such as scp or rsync.

vtium also avoids sandboxing the entire systemd service. Your login session would inherit those restrictions. Instead, vtium applies limits to [specific processes](security.md#root-for-the-console-fewer-rights-for-the-helpers).
