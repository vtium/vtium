# VTium's concepts

A Linux virtual terminal (VT) is the screen you switch to with Ctrl+Alt and a function key. vtium can run the login prompt there, then display your shell and the programs you start. One VT can even serve several people at separate monitors.

## Working at the console

- [Using vtium](using-vtium.md) covers settings, copying and pasting, links, and keyboard shortcuts.
- [The on-screen display](osd-and-notices.md) tells you where your keystrokes go and warns you about configuration errors.
- [Escape sequences](escape-sequences.md) let programs move the cursor, change colors, and ask the terminal about its settings.
- [What vtium does not do](what-vtium-does-not-do.md) explains when to reach for a tool like tmux.

## Changing the appearance

A [look](looks.md) combines a font set, size, color scheme, and effects. The [font helper](fonts.md) renders characters from the fonts in the set. Only [active resources](resources.md) that pass the system's ownership checks can appear on a login screen.

## Sharing a machine

- [From keyboards to displays](flows.md) shows how to read the connections on the **Flow** tab, from a single terminal to a kiosk with an operator's console.
- [Display groups](heads.md) control which screens share a terminal and which keyboards can reach it.
- [Seats and sessions](seats-and-sessions.md) explains who controls the devices and what happens to a login session when you switch VTs.

## Behind the login prompt

Start with [What vtium is](what-vtium-is.md) to see how the same terminal fits a small panel and a desktop monitor. [The suite](suite.md) introduces the programs you install. [Deployment and start-up](start-up.md) follows a VT from boot to login.

[How vtium works](how-vtium-works.md) traces a keystroke through the system. [Security](security.md) explains why the console runs as root and how vtium limits what programs in your session can do.

For a closer look at development, see [How vtium is built](how-vtium-is-built.md) and [How vtium is judged](how-vtium-is-judged.md).
