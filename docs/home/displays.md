# Multiple displays

By default, every display shows the same terminal. For a presentation, you can plug in a projector and keep working on your laptop. For a kiosk, you might want the public display to show an application while you use a shell on a second monitor.

![Two panels. In the first, one head, desk, shows on an 800×480 panel and on a 1920×1080 monitor. Both show a grid of 100 columns by 30 rows, the grid that the smaller display holds, and the larger display draws bigger characters. In the second, the head panel shows on the 800×480 panel with a grid of 100×30, and the head desk shows on the 1920×1080 monitor with a grid of 240×67. Each head has a grid sized for its own display, and its own sessions. A note says that the grids are counted in character cells for an 8×16 font.](../figures/concepts-heads-mirror.svg)

In **Flow**, a **display group** is a set of screens that share a terminal. Older configuration files and some commands call this a *head*. A group can span graphics cards. When you mirror a small screen on a large monitor, both show the same number of rows and columns.

Each group can have its own look and several consoles. Each console has its own login and scrollback. You can switch between consoles on one group without changing what anyone sees on the others.

## Assign displays and keyboards

Run `vtium identify` to label the physical displays for five seconds. Open `vtium config tui` and follow the connections in **Flow**. A rule can match a monitor by its connector, graphics card, or reported identity. The first matching rule wins.

To let several people share a machine, assign each station a display, keyboard, and mouse. The closed policy ignores unassigned keyboards. Test your assignments before enabling it so you can still log in. See [Set up separate stations](../heads.md#stations-one-person-to-each-head).

## Width changes and restarts

If you change fonts or connect a smaller display, vtium rewraps text to fit, including the scrollback. A normal vtium restart preserves your sessions. After a crash under systemd, the default open policy restores the usual login prompt and ends those sessions.

See [Display configurations](../showcase/displays-and-vts.md) for examples and [Logins and sessions](../concepts/security.md#logins-and-sessions) for details.
