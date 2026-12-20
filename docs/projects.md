# Where to find vtium

[Try vtium in your browser](https://vtium.github.io/vtium-demo/) or [download a virtual machine](https://github.com/vtium/vtium-demo/releases) for QEMU or VirtualBox. Log in as `demo` with no password. Run `vtium-demo-help` to see what you can try.

## Projects using vtium

### TetronOS

[TetronOS](https://tetronos.github.io/tetron-os/) runs a desktop on the Linux console. Its Server and Desktop editions use vtium for the login screen. After you log in, `tetron-wm` manages windows in the terminal.

On a TetronOS machine, press Ctrl+Alt+F3 for the main console. You can start another session with Ctrl+Alt+F4 or Ctrl+Alt+F5, and Ctrl+Alt+F1 takes you to a rescue login. See how TetronOS [sets up the consoles](https://github.com/tetronos/tetron-os/blob/main/packaging/files/tetronos-console/postinst) and [chooses a font and display density](https://github.com/tetronos/tetron-os/blob/main/packaging/files/tetronos-console/vtium.conf).

### Your project here?

Are you building a homemade terminal, setting up a lab, or putting together a distribution? We'd love to see where vtium turns up next. [Tell us about it](https://github.com/vtium/vtium/issues/new?template=project.yml) or [send a pull request](https://github.com/vtium/vtium/edit/main/docs/projects.md). A link and a sentence about how you use vtium are plenty.

## Arch Linux packages

For the latest release, start with [vtium](https://aur.archlinux.org/packages/vtium) in the Arch User Repository (AUR).

| If you want | Choose |
|---|---|
| The console with extra font sets | [vtium-full](https://aur.archlinux.org/packages/vtium-full) |
| Extra font sets for an existing installation | [vtium-fonts](https://aur.archlinux.org/packages/vtium-fonts) |
| The latest code from the main branch | [vtium-git](https://aur.archlinux.org/packages/vtium-git) |
| The terminal description for programs that use terminfo | [vtium-terminfo](https://aur.archlinux.org/packages/vtium-terminfo) or [vtium-terminfo-git](https://aur.archlinux.org/packages/vtium-terminfo-git) |

Each console package depends on a matching terminfo package and enables vtium on every free virtual terminal by default. See [how to try it on one console](tutorial-try-vtium.md) or [install it on Arch Linux](install.md#arch-linux).

## Building a package

The [Arch packaging repository](https://github.com/vtium/vtium-arch) also has recipes for smaller systems. The [Debian packaging repository](https://github.com/vtium/vtium-debian) tracks work on packages for Debian 13 and later. For other distributions, see [how to build vtium from source](install.md#from-a-checkout).
