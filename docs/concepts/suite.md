# The suite

When you switch to a virtual terminal (VT), `vtium` handles the display, keyboard, and login prompt. To change the configuration, run `vtium config tui` as your usual user. This opens `vtium-config`, also available as `vtcfg`. You can run the editor in a desktop terminal, but live trials need a vtium console.

## Commands you run

| Task | Command | Where to start |
|---|---|---|
| See what runs on each VT | `vtium console status` | [Reading the status](../troubleshooting.md#reading-vtium-console-status) |
| Choose which VTs use vtium | `vtium console enable`, `disable`, or `fallback` as root | [Installation](../install.md#giving-vtium-a-vt) |
| Blank or wake the screens on VT 5 | `vtium blank --vt 5` or `vtium wake --vt 5` as root | [Using vtium](using-vtium.md) |
| Check a file without applying it | `vtium check-config FILE` | [Configuration keys](../config.md) |
| Inspect the draft's device assignments | `vtium config flow` | [From keyboards to displays](flows.md) |
| Preview a font or list font sets | `vtium config preview` or `vtium config fonts` | [Choose a font](../fonts.md) |
| Create a font set in your draft | `vtium config new-frit` | [Your first font set](../tutorial-first-frit.md) |
| Try a look in the current session | `vtium config look use NAME` | [Looks and effects](looks.md) |
| Review and install a draft | `vtium config diff`, then `vtium config install` | [Change the configuration](../change-the-configuration.md) |
| Collect diagnostic information | `vtium config report` | [Reporting a problem](../troubleshooting.md#collecting-a-report-and-filing-an-issue) |
| Copy text from a pipeline | Pipe the output to `vt copy`, from [vtium-tools](https://github.com/vtium/vtium-tools) | [Selection and the clipboard](using-vtium.md#selection-and-the-clipboard) |

## What runs as root, and what as the user

The service starts with enough privileges to open the VT, control devices, and launch the login program. Your shell and the configuration editor run under your account. When you save, the editor uses sudo for the steps that need administrator access.

The diagram groups the programs by privilege. The packaged console can split its own work across several accounts, as described below.

![Three bands. The top band runs as root. It holds the kernel's devices (the VT, the display, keyboards and pointers), joined to vtium, the console. It also holds vtium-config apply, under sudo, which writes vtium.conf and frits into /etc/vtium, where vtium reads them. Below the top band, the pty is joined to vtium by bytes both ways. Beside the pty, a band that runs as nobody holds the font helper, vtium-font-helper. vtium starts it and talks to it over two pipes. The bottom band runs as the user who logged in. It holds vtium config look use, vtium-tools with vt copy and vt art, and shell and programs, each joined to the pty. It also holds vtium-image, the image helper, which runs as vtium-image or nobody before anyone logs in. vtium starts it and talks to it over a socket pair. On the right of the bottom band are vtium config preview, vtium config set KEY VALUE with the draft's other commands, and vtium config new-frit with its templates. The last two hand vtium.conf or a frit to vtium-config apply, under sudo once for each install.](../figures/concepts-pieces.svg)

On a system that supports the [privilege split](security.md#root-for-the-console-fewer-rights-for-the-helpers), a small process keeps control of the devices and login as root. A separate process renders the screen as `vtium`. In builds with session processes, each console's terminal state belongs to a process running as `vtium-session`. The minimal build runs these parts together as root.

vtium starts two kinds of helper as needed.

- `vtium-font-helper` reads [active fonts](resources.md) and renders the characters a font set needs. The console has a [built-in font](fonts.md) for startup and fallback.
- `vtium-image` decodes images in builds with image support. During a login session it uses the logged-in user's identity. Before login it can only decode images supplied directly in the terminal output.

The [security model](security.md) explains the limits on each helper. Programs in your session communicate with the terminal over a pseudoterminal (PTY). See [How vtium works](how-vtium-works.md) for the path from input to screen.

## Files programs use

- A [systemd unit](../systemd.md) can start vtium in place of getty, the usual login prompt on a VT.
- `/etc/vtium/vtium.conf` holds [settings, display groups, looks, and routing rules](using-vtium.md#the-files). A `.vtfrit` file defines a font set.
- The [terminfo entry](https://github.com/vtium/vtium/blob/main/crates/vtium/README.md) tells programs which terminal features they can use.
